//! Account creation, password verification and session issuance.
use super::{
    HttpResult, Server, blocking, internal,
    session::{AccountSession, WEB_ACCOUNT, WEB_TASKS},
};
use crate::accounts::{enabled, log_admin, open, security_event, workspace};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
};
use dayplify_core::{
    store::{Store, digest},
    sync::valid_credentials,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Arc};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Credentials {
    username: String,
    password: String,
}

impl Credentials {
    fn validated(mut self) -> HttpResult<Self> {
        self.username = self.username.trim().to_owned();
        if !valid_credentials(&self.username, &self.password) {
            return Err(StatusCode::BAD_REQUEST);
        }
        Ok(self)
    }
}

// All password operations share the same memory/concurrency budget. Keep the
// permit on the worker thread even if the HTTP request is cancelled.
async fn with_hashing<T: Send + 'static>(
    server: Arc<Server>,
    operation: impl FnOnce(&mut Connection, &Path) -> HttpResult<T> + Send + 'static,
) -> HttpResult<T> {
    let permit = server
        .hashing
        .clone()
        .try_acquire_owned()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    blocking(move || {
        let _permit = permit;
        let mut db = open(&server.dir).map_err(internal)?;
        operation(&mut db, &server.dir)
    })
    .await
}

// This is a display hint, never an identity. Don't store arbitrary client strings.
fn platform(headers: &HeaderMap) -> Option<&'static str> {
    let value = headers.get("x-dayplify-platform")?.to_str().ok()?;
    ["windows", "macos", "ios", "android", "linux"]
        .into_iter()
        .find(|&os| os == value)
}

pub(super) async fn register(
    State(server): State<Arc<Server>>,
    headers: HeaderMap,
    body: Result<Json<Credentials>, JsonRejection>,
) -> HttpResult<Json<Value>> {
    let input = body.map_err(|e| e.status())?.0.validated()?;
    let platform = platform(&headers);
    let limit = server.limits.max_accounts;
    with_hashing(server, move |db, dir| {
        create_account(db, dir, input, true, limit, |tx, id, username| {
            issue_session(tx, id, username, platform, "register")
        })
    })
    .await
}

pub(super) async fn login(
    State(server): State<Arc<Server>>,
    headers: HeaderMap,
    body: Result<Json<Credentials>, JsonRejection>,
) -> HttpResult<Json<Value>> {
    sign_in(server, body, platform(&headers)).await
}

pub(super) async fn portal_login(
    State(server): State<Arc<Server>>,
    body: Result<Json<Credentials>, JsonRejection>,
) -> HttpResult<Json<Value>> {
    sign_in(server, body, Some(WEB_ACCOUNT)).await
}

pub(super) async fn tasks_login(
    State(server): State<Arc<Server>>,
    body: Result<Json<Credentials>, JsonRejection>,
) -> HttpResult<Json<Value>> {
    sign_in(server, body, Some(WEB_TASKS)).await
}

async fn sign_in(
    server: Arc<Server>,
    body: Result<Json<Credentials>, JsonRejection>,
    platform: Option<&'static str>,
) -> HttpResult<Json<Value>> {
    let input = body.map_err(|e| e.status())?.0.validated()?;
    with_hashing(server, move |db, _| {
        let (id, username, encoded) = verify_password(db, &input, Attempt::Login(platform))?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        // Password verification happens outside the write transaction. A reset,
        // lockout or suspension in the meantime must prevent session issuance.
        let updated = tx
            .execute(
                "UPDATE accounts SET failures=0,retry_at=0
                 WHERE id=?1 AND disabled=0 AND password_hash=?2 AND retry_at<=unixepoch()",
                (id.to_string(), encoded),
            )
            .map_err(internal)?;
        if updated != 1 {
            return Err(StatusCode::UNAUTHORIZED);
        }
        let session = issue_session(&tx, id, &username, platform, "login")?;
        tx.commit().map_err(internal)?;
        Ok(session)
    })
    .await
}

pub(super) async fn admin_create(server: Arc<Server>, input: Credentials) -> HttpResult<Uuid> {
    let input = input.validated()?;
    let limit = server.limits.max_accounts;
    with_hashing(server, move |db, dir| {
        create_account(db, dir, input, false, limit, |tx, id, _| {
            log_admin(tx, "create", Some(id)).map_err(internal)?;
            Ok(id)
        })
    })
    .await
}

pub(super) async fn admin_reset(server: Arc<Server>, id: Uuid, password: String) -> HttpResult<()> {
    with_hashing(server, move |db, _| {
        let key = id.to_string();
        let username: String = db
            .query_row("SELECT username FROM accounts WHERE id=?1", [&key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;
        if !valid_credentials(&username, &password) {
            return Err(StatusCode::BAD_REQUEST);
        }
        let hash = hash_password(&password)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        tx.execute(
            "UPDATE accounts SET password_hash=?1, failures=0, retry_at=0 WHERE id=?2",
            (hash, &key),
        )
        .map_err(internal)?;
        tx.execute("DELETE FROM sessions WHERE account_id=?1", [&key])
            .map_err(internal)?;
        log_admin(&tx, "reset_password", Some(id)).map_err(internal)?;
        tx.commit().map_err(internal)
    })
    .await
}

fn hash_password(password: &str) -> HttpResult<String> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(internal)?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(internal)?
        .to_string())
}

enum Attempt<'a> {
    Login(Option<&'a str>),
    Change(&'a AccountSession),
}

fn verify_password(
    db: &mut Connection,
    input: &Credentials,
    attempt: Attempt<'_>,
) -> HttpResult<(Uuid, String, String)> {
    let record = db
        .query_row(
            "SELECT id,username,password_hash,retry_at>unixepoch() FROM accounts
             WHERE username=?1 AND disabled=0",
            [&input.username],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            },
        )
        .optional()
        .map_err(internal)?;
    let Some((id, username, encoded, throttled)) = record else {
        // Unknown and disabled accounts incur the same cost as a wrong password.
        hash_password(&input.password)?;
        return Err(StatusCode::UNAUTHORIZED);
    };
    let account: Uuid = id.parse().map_err(internal)?;
    if throttled {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let hash = PasswordHash::new(&encoded).map_err(internal)?;
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &hash)
        .is_err()
    {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        let (status, platform) = match attempt {
            Attempt::Login(platform) => (StatusCode::UNAUTHORIZED, platform),
            Attempt::Change(session) => {
                // Session revocation may have committed during verification.
                // Apply the same transaction check as on a successful change.
                session.check(&tx)?;
                (StatusCode::FORBIDDEN, session.platform.as_deref())
            }
        };
        let updated = tx
            .execute(
                "UPDATE accounts SET failures=(failures+1)%8,
            retry_at=CASE WHEN failures=7 THEN unixepoch()+60 ELSE retry_at END
            WHERE id=?1 AND disabled=0 AND password_hash=?2 AND retry_at<=unixepoch()",
                (&id, &encoded),
            )
            .map_err(internal)?;
        if updated == 1 {
            security_event(&tx, account, "login_failed", platform).map_err(internal)?;
        }
        tx.commit().map_err(internal)?;
        return Err(status);
    }
    Ok((account, username, encoded))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PasswordChange {
    current_password: String,
    new_password: String,
}

pub(super) async fn change_password(
    session: AccountSession,
    body: Result<Json<PasswordChange>, JsonRejection>,
) -> HttpResult<StatusCode> {
    let Json(input) = body.map_err(|e| e.status())?;
    with_hashing(session.server.clone(), move |db, _| {
        // Skip hashing if the session ended during form submission.
        session.check(db)?;
        let id = session.account.to_string();
        let username: String = db
            .query_row("SELECT username FROM accounts WHERE id=?1", [&id], |r| {
                r.get(0)
            })
            .map_err(internal)?;
        if !valid_credentials(&username, &input.new_password)
            || input.current_password == input.new_password
        {
            return Err(StatusCode::BAD_REQUEST);
        }
        let current = Credentials {
            username,
            password: input.current_password,
        }
        .validated()?;
        let (_, _, encoded) = verify_password(db, &current, Attempt::Change(&session))?;
        let hash = hash_password(&input.new_password)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        session.check(&tx)?;
        let updated = tx
            .execute(
                "UPDATE accounts SET password_hash=?1,failures=0,retry_at=0
             WHERE id=?2 AND password_hash=?3 AND retry_at<=unixepoch()",
                (hash, &id, encoded),
            )
            .map_err(internal)?;
        if updated == 0 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        session.remove_others(&tx)?;
        security_event(
            &tx,
            session.account,
            "change_password",
            session.platform.as_deref(),
        )
        .map_err(internal)?;
        tx.commit().map_err(internal)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

fn create_account<T>(
    db: &mut Connection,
    dir: &Path,
    input: Credentials,
    self_registration: bool,
    max_accounts: Option<u32>,
    finish: impl FnOnce(&Connection, Uuid, &str) -> HttpResult<T>,
) -> HttpResult<T> {
    if self_registration && !enabled(db).map_err(internal)? {
        return Err(StatusCode::FORBIDDEN);
    }
    let hash = hash_password(&input.password)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    // Recheck after hashing, inside the write transaction, in case an
    // administrator closed registration during the request.
    if self_registration && !enabled(&tx).map_err(internal)? {
        return Err(StatusCode::FORBIDDEN);
    }
    if let Some(max) = max_accounts {
        let full: bool = tx
            .query_row("SELECT count(*)>=?1 FROM accounts", [max], |r| r.get(0))
            .map_err(internal)?;
        if full {
            return Err(StatusCode::INSUFFICIENT_STORAGE);
        }
    }
    let users = dir.join("users");
    fs::create_dir_all(&users).map_err(internal)?;
    let tmp = tempfile::tempdir_in(&users).map_err(internal)?;
    let id = Store::open(tmp.path())
        .and_then(|store| store.identity())
        .map_err(internal)?;
    let inserted = tx
        .execute(
            "INSERT INTO accounts(id,username,password_hash,created_at)
             VALUES(?1,?2,?3,unixepoch()) ON CONFLICT(username) DO NOTHING",
            params![id.to_string(), input.username, hash],
        )
        .map_err(internal)?;
    if inserted == 0 {
        return Err(StatusCode::CONFLICT);
    }
    let result = finish(&tx, id, &input.username)?;
    let destination = workspace(dir, id);
    fs::rename(tmp.path(), &destination).map_err(internal)?;
    if let Err(error) = tx.commit() {
        // A deferred constraint or I/O failure can surface only at COMMIT.
        // Return the fresh workspace to its TempDir for cleanup only after
        // confirming rollback. Keep it intact if the outcome is uncertain.
        if db.is_autocommit()
            && db
                .query_row(
                    "SELECT NOT EXISTS(SELECT 1 FROM accounts WHERE id=?1)",
                    [id.to_string()],
                    |row| row.get::<_, bool>(0),
                )
                .unwrap_or(false)
        {
            fs::rename(destination, tmp.path()).map_err(internal)?;
        }
        return Err(internal(error));
    }
    Ok(result)
}

fn issue_session(
    tx: &Connection,
    id: Uuid,
    username: &str,
    platform: Option<&str>,
    action: &str,
) -> HttpResult<Json<Value>> {
    // Both browser platform names are reserved for their own login endpoints.
    // The native platform header allowlist cannot select either scope.
    let portal = matches!(platform, Some(WEB_ACCOUNT | WEB_TASKS));
    let lifetime = if portal { 30 * 60 } else { 90 * 86400 };
    let token = format!("dp_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    tx.execute("DELETE FROM sessions WHERE expires<=unixepoch()", [])
        .map_err(internal)?;
    tx.execute(
        "INSERT INTO sessions(token_hash,account_id,expires,session_id,issued_at,platform,portal,last_active)
         VALUES(?1,?2,unixepoch()+?5,?3,unixepoch(),?4,?6,unixepoch())",
        params![
            digest(token.as_bytes()),
            id.to_string(),
            Uuid::new_v4().to_string(),
            platform,
            lifetime,
            portal
        ],
    )
    .map_err(internal)?;
    tx.execute(
        "UPDATE accounts SET last_login=unixepoch() WHERE id=?1",
        [id.to_string()],
    )
    .map_err(internal)?;
    security_event(tx, id, action, platform).map_err(internal)?;
    Ok(Json(
        json!({"username":username,"account_id":id,"token":token}),
    ))
}
