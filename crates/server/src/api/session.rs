//! Resolve bearer tokens and limit each authenticated request to its account.
use super::{HttpResult, Server, TransferPermit, blocking, internal};
use crate::accounts;
use axum::{
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
};
use dayplify_core::store::{Store, digest};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::{path::Path, sync::Arc};
use uuid::Uuid;

pub(super) const WEB_ACCOUNT: &str = "web";
pub(super) const WEB_TASKS: &str = "web_tasks";

// Each handler accepts a set of session kinds. Only logout accepts all three.
const SYNC: u8 = 1;
const ACCOUNT: u8 = 2;
const TASKS: u8 = 4;

fn resolve(dir: &Path, hash: &str, allowed: u8) -> HttpResult<(Uuid, Option<String>)> {
    let db = accounts::open(dir).map_err(internal)?;
    let (id, platform, portal, idle): (String, Option<String>, bool, bool) = db
        .query_row(
            "SELECT s.account_id,s.platform,s.portal,coalesce(s.last_active,0)<=unixepoch()-300
             FROM sessions s JOIN accounts a ON a.id=s.account_id
             WHERE s.token_hash=?1 AND s.expires>unixepoch() AND a.disabled=0",
            [hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(internal)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    // Native platform hints are never credentials. Only portal sessions have
    // a server-assigned platform that distinguishes the two browser logins.
    let kind = match (portal, platform.as_deref()) {
        (false, _) => SYNC,
        (true, Some(WEB_ACCOUNT)) => ACCOUNT,
        (true, Some(WEB_TASKS)) => TASKS,
        _ => return Err(StatusCode::UNAUTHORIZED),
    };
    if allowed & kind == 0 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    // At most one write per five minutes per active session. This display
    // hint is best effort and never extends the absolute expiration.
    if idle {
        let _ = db.execute(
            "UPDATE sessions SET last_active=unixepoch()
             WHERE token_hash=?1 AND coalesce(last_active,0)<=unixepoch()-300",
            [hash],
        );
    }
    Ok((id.parse().map_err(internal)?, platform))
}

// Only the session record selects a workspace. No path, user id or sync
// instance supplied by a client is ever used to route a request.
pub(super) struct Session<const ALLOWED: u8 = SYNC> {
    pub(super) server: Arc<Server>,
    pub(super) account: Uuid,
    pub(super) token_hash: String,
    pub(super) platform: Option<String>,
    _transfer: Option<TransferPermit>,
}

pub(super) type AccountSession = Session<{ SYNC | ACCOUNT }>;
pub(super) type TaskSession = Session<TASKS>;
type LogoutSession = Session<{ SYNC | ACCOUNT | TASKS }>;

impl<const ALLOWED: u8> FromRequestParts<Arc<Server>> for Session<ALLOWED> {
    type Rejection = StatusCode;
    async fn from_request_parts(parts: &mut Parts, server: &Arc<Server>) -> HttpResult<Self> {
        let mut values = parts.headers.get_all("authorization").into_iter();
        let token = values
            .next()
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .filter(|_| values.next().is_none())
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let token_hash = digest(token.as_bytes());
        let transfer = parts.extensions.remove::<TransferPermit>();
        let server = server.clone();
        blocking(move || {
            let (account, platform) = resolve(&server.dir, &token_hash, ALLOWED)?;
            Ok(Session {
                platform,
                server,
                account,
                token_hash,
                _transfer: transfer,
            })
        })
        .await
    }
}

impl<const ALLOWED: u8> Session<ALLOWED> {
    pub(super) async fn workspace<T: Send + 'static>(
        self,
        f: impl FnOnce(&mut Store) -> HttpResult<T> + Send + 'static,
    ) -> HttpResult<T> {
        const { assert!(matches!(ALLOWED, SYNC | TASKS)) };
        blocking(move || {
            let path = accounts::workspace(&self.server.dir, self.account);
            if !path.join("dayplify.db").is_file() {
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            }
            let mut store = Store::open(path).map_err(internal)?;
            if store.identity().map_err(internal)? != self.account {
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            }
            // The extractor authenticates before reading the body. A slow
            // upload or time spent waiting on the workspace can outlive the
            // session. Recheck just before starting the requested operation.
            self.check(&accounts::open(&self.server.dir).map_err(internal)?)?;
            f(&mut store)
        })
        .await
    }

    /// Recheck with the authenticated account and token. For changes in the
    /// account database, use the same transaction as the change.
    pub(super) fn check(&self, db: &Connection) -> HttpResult<()> {
        let valid: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sessions s JOIN accounts a ON s.account_id=a.id
             WHERE s.token_hash=?1 AND a.id=?2 AND a.disabled=0 AND s.expires>unixepoch())",
                (&self.token_hash, self.account.to_string()),
                |r| r.get(0),
            )
            .map_err(internal)?;
        valid.then_some(()).ok_or(StatusCode::UNAUTHORIZED)
    }

    pub(super) async fn change(
        self,
        action: &'static str,
        apply: impl FnOnce(&Connection, &Self) -> HttpResult<()> + Send + 'static,
    ) -> HttpResult<StatusCode> {
        const { assert!(ALLOWED & ACCOUNT != 0) };
        blocking(move || {
            let mut db = accounts::open(&self.server.dir).map_err(internal)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(internal)?;
            self.check(&tx)?;
            apply(&tx, &self)?;
            accounts::security_event(&tx, self.account, action, self.platform.as_deref())
                .map_err(internal)?;
            tx.commit().map_err(internal)?;
            Ok(StatusCode::NO_CONTENT)
        })
        .await
    }
}

pub(super) async fn logout(session: LogoutSession) -> HttpResult<StatusCode> {
    session
        .change("logout", |db, session| {
            db.execute(
                "DELETE FROM sessions WHERE token_hash=?1",
                [&session.token_hash],
            )
            .map_err(internal)?;
            Ok(())
        })
        .await
}
