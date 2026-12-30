//! Synchronization and file endpoints for an authenticated workspace.
use super::{HttpResult, internal, session::Session};
use axum::{
    Json,
    body::Bytes,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use dayplify_core::model::{Exchange, valid_hash};
use serde_json::{Value, json};

pub(super) async fn info(session: Session) -> HttpResult<Json<Value>> {
    session
        .workspace(|db| {
            Ok(Json(json!({
                "instance":db.identity().map_err(internal)?,
                "generation":db.generation().map_err(internal)?,
                "protocol":1, "list_groups":true, "sync_receipts":true
            })))
        })
        .await
}

pub(super) async fn exchange(
    session: Session,
    Json(request): Json<Exchange>,
) -> HttpResult<Response> {
    session
        .workspace(move |db| {
            if request.instance != db.identity().map_err(internal)?
                || request.generation != db.generation().map_err(internal)?
            {
                return Err(StatusCode::CONFLICT);
            }
            let page = db.exchange(&request).map_err(|e| {
                if e.is::<rusqlite::Error>() || e.is::<serde_json::Error>() {
                    StatusCode::INTERNAL_SERVER_ERROR
                } else {
                    StatusCode::UNPROCESSABLE_ENTITY
                }
            })?;
            // Serialize potentially multi-megabyte pages on the worker too.
            Ok(Json(page).into_response())
        })
        .await
}

pub(super) async fn upload(
    session: Session,
    Path(hash): Path<String>,
    data: Bytes,
) -> HttpResult<StatusCode> {
    session
        .workspace(move |db| {
            db.save_blob(&hash, &data).map_err(|e| {
                if e.is::<std::io::Error>() || e.is::<tempfile::PersistError>() {
                    StatusCode::INTERNAL_SERVER_ERROR
                } else {
                    StatusCode::UNPROCESSABLE_ENTITY
                }
            })?;
            Ok(StatusCode::NO_CONTENT)
        })
        .await
}

pub(super) async fn download(session: Session, Path(hash): Path<String>) -> HttpResult<Vec<u8>> {
    if !valid_hash(&hash) {
        return Err(StatusCode::NOT_FOUND);
    }
    session
        .workspace(move |db| {
            db.blob(&hash).map_err(|e| {
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                {
                    StatusCode::NOT_FOUND
                } else {
                    // An existing but unreadable or corrupt attachment is a
                    // storage fault. Do not report it as a missing object.
                    StatusCode::INTERNAL_SERVER_ERROR
                }
            })
        })
        .await
}
