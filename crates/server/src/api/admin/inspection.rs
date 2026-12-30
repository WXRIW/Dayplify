//! Read only metadata. Never load workspace records, blob bodies or token hashes.
use super::{HttpResult, Server, accounts, blocking, internal, require_account};
use axum::{
    Json,
    extract::{Path, State},
};
use dayplify_core::model::valid_hash;
use serde::Serialize;
use std::{fs, io, path::Path as FsPath, sync::Arc};
use uuid::Uuid;

#[derive(Serialize)]
pub(super) struct AccountDetails {
    sessions: Vec<Session>,
    storage: Option<Storage>,
}

#[derive(Serialize)]
struct Session {
    id: String,
    issued_at: Option<i64>,
    expires: i64,
    platform: Option<String>,
}

#[derive(Serialize)]
struct Storage {
    database_bytes: u64,
    attachment_bytes: u64,
    attachment_count: u64,
}

// Read sizes only when a single account is opened. SQLite's WAL may come and
// go between calls, and an inaccessible workspace must not block revocation.
fn storage(dir: &FsPath) -> io::Result<Storage> {
    let files = dir.join("files");
    let database = dir.join("dayplify.db").symlink_metadata()?;
    if !database.is_file() || !files.symlink_metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut usage = Storage {
        database_bytes: database.len(),
        attachment_bytes: 0,
        attachment_count: 0,
    };
    match dir.join("dayplify.db-wal").symlink_metadata() {
        Ok(meta) if meta.is_file() => usage.database_bytes += meta.len(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }
    for file in fs::read_dir(files)? {
        let file = file?;
        if file.file_name().to_str().is_some_and(valid_hash) {
            let meta = file.metadata()?;
            if meta.is_file() {
                usage.attachment_count += 1;
                usage.attachment_bytes += meta.len();
            }
        }
    }
    Ok(usage)
}

pub(super) async fn account(
    State(server): State<Arc<Server>>,
    Path(id): Path<Uuid>,
) -> HttpResult<Json<AccountDetails>> {
    blocking(move || {
        let db = accounts::open(&server.dir).map_err(internal)?;
        require_account(&db, id)?;
        let sessions = db
            .prepare(
                "SELECT session_id, issued_at, expires, platform FROM sessions
                 WHERE account_id=?1 AND expires>unixepoch()
                 ORDER BY expires DESC, rowid DESC",
            )
            .map_err(internal)?
            .query_map([id.to_string()], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    issued_at: row.get(1)?,
                    expires: row.get(2)?,
                    platform: row.get(3)?,
                })
            })
            .map_err(internal)?
            .collect::<rusqlite::Result<_>>()
            .map_err(internal)?;
        let storage = storage(&accounts::workspace(&server.dir, id)).ok();
        Ok(Json(AccountDetails { sessions, storage }))
    })
    .await
}

#[derive(Serialize)]
pub(super) struct Events {
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Event {
    at: i64,
    action: String,
    username: Option<String>,
}

pub(super) async fn events(State(server): State<Arc<Server>>) -> HttpResult<Json<Events>> {
    blocking(move || {
        let db = accounts::open(&server.dir).map_err(internal)?;
        let events = db
            .prepare(
                "SELECT e.at, e.action, a.username FROM admin_events e
                 LEFT JOIN accounts a ON a.id=e.account_id ORDER BY e.id DESC LIMIT 200",
            )
            .map_err(internal)?
            .query_map([], |row| {
                Ok(Event {
                    at: row.get(0)?,
                    action: row.get(1)?,
                    username: row.get(2)?,
                })
            })
            .map_err(internal)?
            .collect::<rusqlite::Result<_>>()
            .map_err(internal)?;
        Ok(Json(Events { events }))
    })
    .await
}
