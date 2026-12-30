//! Web administration is optional and independent of sync accounts and sessions.
mod inspection;

use super::{HttpResult, Server, auth, blocking, internal};
use crate::accounts;
use anyhow::{Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, Redirect, Response},
    routing::{get, post},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub(super) fn routes(token: &str) -> Result<Router<Arc<Server>>> {
    ensure!(
        (32..=256).contains(&token.len())
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b)),
        "管理令牌必须为 32 至 256 位英文字母、数字或 ._~-"
    );
    // Keep only a fixed-size digest in the router. Authenticate every API
    // request before axum extracts a path parameter or reads a JSON body.
    let expected: [u8; 32] = Sha256::digest(token).into();
    let api = Router::new()
        .route("/admin/api/overview", get(overview))
        .route("/admin/api/events", get(inspection::events))
        .route("/admin/api/registration", post(registration))
        .route("/admin/api/accounts", post(create))
        .route("/admin/api/accounts/{id}", get(inspection::account))
        .route("/admin/api/accounts/{id}/password", post(reset_password))
        .route("/admin/api/accounts/{id}/status", post(set_status))
        .route("/admin/api/accounts/{id}/unlock", post(unlock))
        .route("/admin/api/accounts/{id}/revoke", post(revoke))
        .route(
            "/admin/api/accounts/{id}/sessions/{session_id}/revoke",
            post(revoke_session),
        )
        .layer(DefaultBodyLimit::max(4096))
        .route_layer(middleware::from_fn_with_state(expected, authorize));

    Ok(Router::new()
        .route("/admin", get(|| async { Redirect::permanent("admin/") }))
        .route(
            "/admin/",
            get(|| async { Html(include_str!("../../web/index.html")) }),
        )
        .route(
            "/admin/mark.svg",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml")],
                    include_str!("../../../../assets/branding/Mark.svg"),
                )
            }),
        )
        .route(
            "/admin/admin.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../web/admin.css"),
                )
            }),
        )
        .route(
            "/admin/admin.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/admin.js"),
                )
            }),
        )
        .merge(api)
        .layer(middleware::map_response(secure_headers)))
}

pub(super) async fn secure_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

pub(super) async fn authorize(
    State(expected): State<[u8; 32]>,
    request: Request,
    next: Next,
) -> HttpResult<Response> {
    let mut values = request.headers().get_all(header::AUTHORIZATION).into_iter();
    let token = values
        .next()
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let actual: [u8; 32] = Sha256::digest(token).into();
    if values.next().is_some() || !bool::from(expected.ct_eq(&actual)) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

#[derive(Serialize)]
struct Overview {
    version: &'static str,
    registration_open: bool,
    total_accounts: u64,
    max_accounts: Option<u32>,
    active_sessions: u64,
    disabled_accounts: u64,
    locked_accounts: u64,
    as_of: i64,
    next_unlock: Option<i64>,
    matched_accounts: u64,
    page: u64,
    page_size: u64,
    accounts: Vec<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    focused_account: Option<Account>,
}

#[derive(Serialize)]
struct Account {
    id: String,
    username: String,
    active_sessions: u64,
    disabled: bool,
    locked_until: Option<i64>,
    created_at: Option<i64>,
    last_login: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Enabled,
    Disabled,
    Locked,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Directory {
    page: Option<u32>,
    page_size: Option<u32>,
    #[serde(default)]
    q: String,
    status: Option<Status>,
    focus: Option<Uuid>,
}

fn read_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        username: row.get(1)?,
        active_sessions: row.get(2)?,
        disabled: row.get(3)?,
        locked_until: row.get(4)?,
        created_at: row.get(5)?,
        last_login: row.get(6)?,
    })
}

// The covering (account_id, expires) index serves each session count.
const ACCOUNT_COLUMNS: &str = "a.id, a.username,
            (SELECT count(*) FROM sessions WHERE account_id=a.id AND expires>?1),
            a.disabled, CASE WHEN a.retry_at>?1 THEN a.retry_at END, a.created_at, a.last_login";

async fn overview(
    State(server): State<Arc<Server>>,
    Query(params): Query<Directory>,
) -> HttpResult<Json<Overview>> {
    let page = u64::from(params.page.unwrap_or(1));
    let page_size = u64::from(params.page_size.unwrap_or(50));
    let term = params.q.trim().to_ascii_lowercase();
    if page == 0
        || !(1..=100).contains(&page_size)
        || term.chars().count() > 64
        || term.contains('\0')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    blocking(move || {
        let mut db = accounts::open(&server.dir).map_err(internal)?;
        let tx = db.transaction().map_err(internal)?;
        let registration_open = accounts::enabled(&tx).map_err(internal)?;
        // Use the same instant and snapshot for counts, lock state and rows,
        // even if a session expires while reading the directory.
        let as_of: i64 = tx
            .query_row("SELECT unixepoch()", [], |r| r.get(0))
            .map_err(internal)?;
        let (total_accounts, active_sessions, disabled_accounts, locked_accounts, next_unlock) = tx
            .query_row(
                "SELECT (SELECT count(*) FROM accounts),
                        (SELECT count(*) FROM sessions WHERE expires>?1),
                        (SELECT count(*) FROM accounts WHERE disabled=1),
                        (SELECT count(*) FROM accounts WHERE disabled=0 AND retry_at>?1),
                        (SELECT min(retry_at) FROM accounts WHERE disabled=0 AND retry_at>?1)",
                [as_of],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(internal)?;

        // Only fixed SQL fragments are interpolated. Bind search text literally
        // so underscores in usernames never act as wildcards.
        let (status, unsearched) = match params.status {
            None => ("1", total_accounts),
            // Keep the username index available for the common enabled list.
            Some(Status::Enabled) => (
                "disabled<>1 AND retry_at<=?1",
                total_accounts - disabled_accounts - locked_accounts,
            ),
            Some(Status::Disabled) => ("disabled=1", disabled_accounts),
            Some(Status::Locked) => ("disabled=0 AND retry_at>?1", locked_accounts),
        };
        // The username index covers substring searches when a term cannot
        // occur in a canonical UUID. Full UUIDs can use a primary key lookup.
        let (search, needle) = if term.is_empty() {
            ("1", term)
        } else if term.len() == 36 && Uuid::try_parse(&term).is_ok() {
            ("id=?2", term)
        } else {
            // Usernames are ASCII. SQLite's built-in LIKE folds ASCII case
            // without allocating a lowercased copy of every username.
            let expr = if term.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
                "(username LIKE ?2 ESCAPE '!' OR id LIKE ?2 ESCAPE '!')"
            } else {
                "username LIKE ?2 ESCAPE '!'"
            };
            let literal = term
                .replace('!', "!!")
                .replace('%', "!%")
                .replace('_', "!_");
            (expr, format!("%{literal}%"))
        };
        let predicate = format!("WHERE {status} AND {search}");
        let matched_accounts: u64 = if needle.is_empty() {
            unsearched
        } else {
            tx.query_row(
                &format!("SELECT count(*) FROM accounts {predicate}"),
                (as_of, &needle),
                |r| r.get(0),
            )
            .map_err(internal)?
        };
        // A status change can remove the final match on a page.
        let page = page.min(matched_accounts.div_ceil(page_size).max(1));
        // Materialize at most one page before computing per-account session
        // counts, even when a selective status index requires a separate sort.
        let mut query = tx
            .prepare(&format!(
                "WITH page AS MATERIALIZED (
                    SELECT rowid AS account_row
                    FROM accounts {predicate} ORDER BY username LIMIT ?3 OFFSET ?4
                 )
                 SELECT {ACCOUNT_COLUMNS} FROM page JOIN accounts AS a ON a.rowid=page.account_row
                 ORDER BY a.username COLLATE NOCASE"
            ))
            .map_err(internal)?;
        let accounts: Vec<Account> = query
            .query_map(
                (as_of, &needle, page_size, (page - 1) * page_size),
                read_account,
            )
            .map_err(internal)?
            .collect::<rusqlite::Result<_>>()
            .map_err(internal)?;
        // Keep the open account dialog accurate when its row moves off the page.
        let focus = params.focus.map(|id| id.to_string());
        let focused_account = match focus {
            Some(id) if !accounts.iter().any(|a| a.id == id) => tx
                .query_row(
                    &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts AS a WHERE a.id=?2"),
                    (as_of, id),
                    read_account,
                )
                .optional()
                .map_err(internal)?,
            _ => None,
        };
        Ok(Json(Overview {
            version: env!("CARGO_PKG_VERSION"),
            registration_open,
            total_accounts,
            max_accounts: server.limits.max_accounts,
            active_sessions,
            disabled_accounts,
            locked_accounts,
            as_of,
            next_unlock,
            matched_accounts,
            page,
            page_size,
            accounts,
            focused_account,
        }))
    })
    .await
}

// Keep malformed request bodies, including password values, out of diagnostics.
async fn create(
    State(server): State<Arc<Server>>,
    body: Result<Json<auth::Credentials>, JsonRejection>,
) -> HttpResult<StatusCode> {
    let Json(input) = body.map_err(|e| e.status())?;
    auth::admin_create(server, input).await?;
    Ok(StatusCode::CREATED)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPassword {
    password: String,
}

async fn reset_password(
    State(server): State<Arc<Server>>,
    Path(id): Path<Uuid>,
    body: Result<Json<NewPassword>, JsonRejection>,
) -> HttpResult<StatusCode> {
    let Json(input) = body.map_err(|e| e.status())?;
    auth::admin_reset(server, id, input.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn require_account(db: &Connection, id: Uuid) -> HttpResult<()> {
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1)",
            [id.to_string()],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(())
}

// The change and its history entry must either both commit or both roll back.
async fn change(
    server: Arc<Server>,
    id: Option<Uuid>,
    action: &'static str,
    apply: impl FnOnce(&Connection) -> HttpResult<()> + Send + 'static,
) -> HttpResult<StatusCode> {
    blocking(move || {
        let mut db = accounts::open(&server.dir).map_err(internal)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        if let Some(id) = id {
            require_account(&tx, id)?;
        }
        apply(&tx)?;
        accounts::log_admin(&tx, action, id).map_err(internal)?;
        tx.commit().map_err(internal)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    open: bool,
}

async fn registration(
    State(server): State<Arc<Server>>,
    Json(input): Json<Registration>,
) -> HttpResult<StatusCode> {
    let action = if input.open {
        "registration_open"
    } else {
        "registration_closed"
    };
    change(server, None, action, move |db| {
        db.execute("UPDATE config SET registration=?1 WHERE id=1", [input.open])
            .map_err(internal)?;
        Ok(())
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountStatus {
    disabled: bool,
}

async fn set_status(
    State(server): State<Arc<Server>>,
    Path(id): Path<Uuid>,
    Json(input): Json<AccountStatus>,
) -> HttpResult<StatusCode> {
    let action = if input.disabled { "disable" } else { "enable" };
    change(server, Some(id), action, move |db| {
        db.execute(
            "UPDATE accounts SET disabled=?1 WHERE id=?2",
            rusqlite::params![input.disabled, id.to_string()],
        )
        .map_err(internal)?;
        if input.disabled {
            clear_sessions(db, id)?;
        }
        Ok(())
    })
    .await
}

async fn unlock(State(server): State<Arc<Server>>, Path(id): Path<Uuid>) -> HttpResult<StatusCode> {
    change(server, Some(id), "unlock", move |db| {
        db.execute(
            "UPDATE accounts SET failures=0, retry_at=0 WHERE id=?1",
            [id.to_string()],
        )
        .map_err(internal)?;
        Ok(())
    })
    .await
}

fn clear_sessions(db: &Connection, id: Uuid) -> HttpResult<()> {
    db.execute("DELETE FROM sessions WHERE account_id=?1", [id.to_string()])
        .map_err(internal)?;
    Ok(())
}

async fn revoke(State(server): State<Arc<Server>>, Path(id): Path<Uuid>) -> HttpResult<StatusCode> {
    change(server, Some(id), "revoke", move |db| clear_sessions(db, id)).await
}

async fn revoke_session(
    State(server): State<Arc<Server>>,
    Path((id, session)): Path<(Uuid, Uuid)>,
) -> HttpResult<StatusCode> {
    change(server, Some(id), "revoke_session", move |db| {
        let affected = db.execute(
            "DELETE FROM sessions WHERE account_id=?1 AND session_id=?2 AND expires>unixepoch()",
            [id.to_string(), session.to_string()],
        ).map_err(internal)?;
        if affected == 0 {
            return Err(StatusCode::NOT_FOUND);
        }
        Ok(())
    })
    .await
}
