//! Online task editing for short-lived browser sessions.
use super::{HttpResult, Server, admin, auth, internal, limit_transfers, session::TaskSession};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, rejection::JsonRejection},
    http::{StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use dayplify_core::{
    model::{Entity, Event, Fields, MAX_EVENT, Record},
    store::ListSnapshot,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc, time::SystemTime};
use uuid::Uuid;

pub(super) fn routes(server: Arc<Server>) -> Router<Arc<Server>> {
    Router::new()
        .route("/v1/tasks", get(snapshot).post(edit))
        .layer(DefaultBodyLimit::max(MAX_EVENT))
        .route_layer(middleware::from_fn_with_state(server, limit_transfers))
        .route(
            "/v1/tasks/login",
            post(auth::tasks_login).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/web", get(|| async { Redirect::permanent("web/") }))
        .route(
            "/web/",
            get(|| async { Html(include_str!("../../web/tasks/index.html")) }),
        )
        .route(
            "/web/web.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../web/tasks/web.css"),
                )
            }),
        )
        .route(
            "/web/web.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/tasks/web.js"),
                )
            }),
        )
        .route(
            "/web/mark.svg",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml")],
                    include_str!("../../../../assets/branding/Mark.svg"),
                )
            }),
        )
        .layer(middleware::map_response(admin::secure_headers))
}

fn editable(key: &str) -> bool {
    matches!(
        key,
        "title"
            | "deleted"
            | "notes"
            | "list"
            | "group"
            | "day"
            | "excluded_day"
            | "star"
            | "done"
            | "due"
    )
}

#[derive(Serialize)]
struct Snapshot<'a> {
    groups: Vec<&'a Record>,
    lists: Vec<ListSnapshot<'a>>,
    tasks: Vec<&'a Record>,
}

async fn snapshot(session: TaskSession) -> HttpResult<Response> {
    session
        .workspace(|db| {
            // Replay the same log as native clients, without checking local
            // file caches or transferring attachments or conflict history.
            let mut state = db.state().map_err(internal)?;
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(internal)?
                .as_millis() as i64;
            let visible =
                |item: &Record| item.deleted_at.is_none_or(|at| at > now - 30 * 86_400_000);
            // Ungrouping leaves every member visible as a standalone list.
            state.groups.retain(|_, item| item.deleted_at.is_none());
            state.lists.retain(|_, item| visible(item));
            state.tasks.retain(|_, item| {
                if !visible(item) {
                    return false;
                }
                match item.fields.get("list").and_then(Value::as_str) {
                    None | Some("inbox") => true,
                    Some(id) => id
                        .parse::<Uuid>()
                        .ok()
                        .and_then(|id| state.lists.get(&id))
                        .is_some_and(|list| list.deleted_at.is_none() || item.deleted_at.is_some()),
                }
            });
            for item in state
                .tasks
                .values_mut()
                .chain(state.lists.values_mut())
                .chain(state.groups.values_mut())
            {
                item.conflicts.clear();
                item.fields.retain(|k, _| editable(k) || k == "remind");
                item.heads.retain(|k, _| editable(k));
            }
            Ok(Json(Snapshot {
                groups: state.groups.values().collect(),
                lists: state.lists.values().map(ListSnapshot::from).collect(),
                tasks: state.tasks.values().collect(),
            })
            .into_response())
        })
        .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    kind: Entity,
    id: Option<Uuid>,
    request_id: Option<Uuid>,
    changes: Fields,
    expected: Option<BTreeMap<String, Uuid>>,
}

async fn edit(
    session: TaskSession,
    body: Result<Json<Edit>, JsonRejection>,
) -> HttpResult<Json<Value>> {
    let edit = body.map_err(|e| e.status())?.0;
    let changes = edit.changes;
    if changes.is_empty()
        || changes.keys().any(|k| !editable(k))
        || (edit.id.is_none()
            && (!changes.contains_key("title") || changes.contains_key("deleted")))
        || (edit.id.is_some() && (edit.expected.is_none() || edit.request_id.is_some()))
        || Event::validate_fields(&edit.kind, &changes).is_err()
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    session
        .workspace(move |db| {
            // Only creations accept a retry key. Old clients without one
            // continue to create a new item on each submission.
            let id = match edit.request_id {
                Some(request_id) => db.create_on_server(edit.kind, changes, request_id),
                None => db.edit_on_server(
                    edit.kind,
                    edit.id,
                    changes,
                    edit.expected.unwrap_or_default(),
                ),
            }
            .map_err(|e| {
                if e.is::<rusqlite::Error>() || e.is::<serde_json::Error>() {
                    StatusCode::INTERNAL_SERVER_ERROR
                } else {
                    StatusCode::CONFLICT
                }
            })?;
            Ok(Json(json!({ "id": id })))
        })
        .await
}
