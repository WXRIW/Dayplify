//! Account self-service. The bearer determines the account for every query.
use super::{HttpResult, Server, admin, auth, blocking, internal, session::AccountSession};
use crate::accounts;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path},
    http::{StatusCode, header},
    middleware,
    response::{Html, Redirect},
    routing::{get, post},
};
use rusqlite::Connection;
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

pub(super) fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route(
            "/account",
            get(|| async { Redirect::permanent("account/") }),
        )
        .route(
            "/account/",
            get(|| async { Html(include_str!("../../web/account/index.html")) }),
        )
        .route(
            "/account/account.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../web/account/account.css"),
                )
            }),
        )
        .route(
            "/account/account.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/account/account.js"),
                )
            }),
        )
        .route(
            "/account/mark.svg",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml")],
                    include_str!("../../../../assets/branding/Mark.svg"),
                )
            }),
        )
        .route("/v1/me/login", post(auth::portal_login))
        .route("/v1/me", get(profile))
        .route("/v1/me/sessions/{id}/revoke", post(revoke))
        .route("/v1/me/sessions/revoke-others", post(revoke_others))
        .route("/v1/me/password", post(auth::change_password))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::map_response(admin::secure_headers))
}

#[derive(Serialize)]
struct Profile {
    username: String,
    created_at: Option<i64>,
    sessions: Vec<Login>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Login {
    id: String,
    current: bool,
    platform: Option<String>,
    issued_at: Option<i64>,
    last_active: Option<i64>,
    expires: i64,
}

#[derive(Serialize)]
struct Event {
    at: i64,
    action: String,
    platform: Option<String>,
}

async fn profile(session: AccountSession) -> HttpResult<Json<Profile>> {
    blocking(move || {
        let mut db = accounts::open(&session.server.dir).map_err(internal)?;
        let tx = db.transaction().map_err(internal)?;
        session.check(&tx)?;
        let id = session.account.to_string();
        let (username,created_at) = tx.query_row(
            "SELECT username, created_at FROM accounts WHERE id=?1",
            [&id], |row| Ok((row.get(0)?, row.get(1)?))
        ).map_err(internal)?;
        let sessions = tx.prepare(
            "SELECT session_id, token_hash=?2 AS is_current, platform, issued_at, last_active, expires
             FROM sessions WHERE account_id=?1 AND expires>unixepoch()
             ORDER BY is_current DESC, last_active DESC, rowid DESC"
        ).map_err(internal)?.query_map(
            (&id, &session.token_hash), |row| Ok(Login {
                id: row.get(0)?, current: row.get(1)?, platform: row.get(2)?,
                issued_at: row.get(3)?, last_active: row.get(4)?, expires: row.get(5)?,
            })
        ).map_err(internal)?.collect::<rusqlite::Result<_>>().map_err(internal)?;
        let events = tx.prepare(
            "SELECT at, action, platform FROM security_events
             WHERE account_id=?1 ORDER BY id DESC LIMIT 50"
        ).map_err(internal)?.query_map([&id], |row| Ok(Event {
            at: row.get(0)?,action: row.get(1)?,platform: row.get(2)?,
        })).map_err(internal)?.collect::<rusqlite::Result<_>>().map_err(internal)?;
        Ok(Json(Profile { username,created_at,sessions,events }))
    }).await
}

impl AccountSession {
    pub(super) fn remove_others(&self, db: &Connection) -> HttpResult<()> {
        db.execute(
            "DELETE FROM sessions WHERE account_id=?1 AND token_hash<>?2",
            (self.account.to_string(), &self.token_hash),
        )
        .map_err(internal)?;
        Ok(())
    }
}

async fn revoke_others(session: AccountSession) -> HttpResult<StatusCode> {
    session
        .change("revoke_others", |db, s| s.remove_others(db))
        .await
}

async fn revoke(session: AccountSession, Path(id): Path<Uuid>) -> HttpResult<StatusCode> {
    session
        .change("revoke_session", move |db, s| {
            let affected = db
                .execute(
                    "DELETE FROM sessions WHERE account_id=?1 AND session_id=?2
             AND token_hash<>?3 AND expires>unixepoch()",
                    (s.account.to_string(), id.to_string(), &s.token_hash),
                )
                .map_err(internal)?;
            if affected == 0 {
                return Err(StatusCode::NOT_FOUND);
            }
            Ok(())
        })
        .await
}
