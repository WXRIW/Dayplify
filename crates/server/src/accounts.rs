//! Account database, per-account paths and local registration policy.
use crate::exclusive;
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub(crate) const DB: &str = "accounts.db";

pub(crate) fn workspace(dir: &Path, id: Uuid) -> PathBuf {
    dir.join("users").join(id.to_string())
}

pub fn initialize(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let _lock = exclusive(dir)?;
    ensure!(
        !dir.join(DB).try_exists()?
            && !dir.join("dayplify.db").try_exists()?
            && !dir.join("users").try_exists()?,
        "已有数据库，请使用现有的配置"
    );
    let tmp = tempfile::tempdir_in(dir)?;
    let mut db = Connection::open(tmp.path().join(DB))?;
    db.execute_batch(
        "CREATE TABLE config(id INTEGER PRIMARY KEY CHECK(id=1), registration INTEGER NOT NULL CHECK(registration IN (0,1)));
         INSERT INTO config VALUES(1,0);
         CREATE TABLE accounts(
            id TEXT PRIMARY KEY NOT NULL, username TEXT NOT NULL COLLATE NOCASE UNIQUE,
            password_hash TEXT NOT NULL, failures INTEGER NOT NULL DEFAULT 0, retry_at INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE sessions(
            token_hash TEXT PRIMARY KEY NOT NULL, account_id TEXT NOT NULL REFERENCES accounts(id),
            expires INTEGER NOT NULL);
         CREATE INDEX expiry ON sessions(expires);")?;
    migrate(&mut db)?;
    drop(db);
    fs::rename(tmp.path().join(DB), dir.join(DB))?;
    Ok(())
}

fn schema_version(db: &Connection) -> Result<i64> {
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    ensure!(matches!(version, 0..=2), "服务端配置无效");
    Ok(version)
}

/// Run on a new database or after taking the server directory lock. Upgrade
/// legacy accounts and sessions in place, leaving unknown timestamps unset.
pub(crate) fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    migrate_in(&tx)?;
    tx.commit()?;
    Ok(())
}

// Backup verification exercises the same upgrade on a private copy and
// rolls it back, preserving the snapshot's original schema for older servers.
pub(crate) fn migrate_in(tx: &Transaction<'_>) -> Result<()> {
    let version = schema_version(tx)?;
    if version == 0 {
        tx.execute_batch(
            "ALTER TABLE accounts ADD COLUMN disabled INTEGER NOT NULL DEFAULT 0 CHECK(disabled IN (0,1));
             ALTER TABLE accounts ADD COLUMN created_at INTEGER;
             ALTER TABLE accounts ADD COLUMN last_login INTEGER;
             ALTER TABLE sessions ADD COLUMN session_id TEXT;
             ALTER TABLE sessions ADD COLUMN issued_at INTEGER;
             ALTER TABLE sessions ADD COLUMN platform TEXT;
             CREATE UNIQUE INDEX session_ids ON sessions(session_id);
             CREATE INDEX account_sessions ON sessions(account_id,expires);
             CREATE TABLE admin_events(
                id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL DEFAULT(unixepoch()),
                action TEXT NOT NULL, account_id TEXT REFERENCES accounts(id));
             PRAGMA user_version=1;",
        )?;
    }
    if version < 2 {
        tx.execute_batch(
            "ALTER TABLE sessions ADD COLUMN last_active INTEGER;
             ALTER TABLE sessions ADD COLUMN portal INTEGER NOT NULL DEFAULT 0 CHECK(portal IN (0,1));
             CREATE INDEX account_status ON accounts(disabled,retry_at);
             CREATE TABLE security_events(
                id INTEGER PRIMARY KEY AUTOINCREMENT, account_id TEXT NOT NULL REFERENCES accounts(id),
                at INTEGER NOT NULL DEFAULT(unixepoch()), action TEXT NOT NULL, platform TEXT);
             CREATE INDEX account_events ON security_events(account_id,id);
             PRAGMA user_version=2;",
        )?;
    }
    // integrity_check alone cannot detect missing tables or columns. Prepare
    // the required projections without reading any account or session data.
    tx.prepare("SELECT id,username,password_hash,failures,retry_at,disabled,created_at,last_login FROM accounts")?;
    tx.prepare("SELECT token_hash,account_id,expires,session_id,issued_at,platform,last_active,portal FROM sessions")?;
    tx.prepare("SELECT id,at,action,account_id FROM admin_events")?;
    tx.prepare("SELECT id,at,action,account_id,platform FROM security_events")?;
    // A legacy server can still have inserted sessions since the last start.
    // Generate public handles independently of the bearer tokens and hashes.
    let missing = tx
        .prepare("SELECT rowid FROM sessions WHERE session_id IS NULL")?
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !missing.is_empty() {
        let mut assign = tx.prepare("UPDATE sessions SET session_id=?1 WHERE rowid=?2")?;
        for rowid in missing {
            assign.execute((Uuid::new_v4().to_string(), rowid))?;
        }
    }
    Ok(())
}

/// Bound retention separately for each account. Never store IPs, credentials
/// or raw user-supplied headers in the activity history.
pub(crate) fn security_event(
    db: &Connection,
    id: Uuid,
    action: &str,
    platform: Option<&str>,
) -> rusqlite::Result<()> {
    let account = id.to_string();
    db.execute(
        "INSERT INTO security_events(account_id,action,platform) VALUES(?1,?2,?3)",
        (&account, action, platform),
    )?;
    db.execute(
        "DELETE FROM security_events WHERE account_id=?1 AND id <
            (SELECT id FROM security_events WHERE account_id=?1 ORDER BY id DESC LIMIT 1 OFFSET 49)",
        [&account],
    )?;
    Ok(())
}

/// Record a successful change in the same transaction as the change itself.
pub(crate) fn log_admin(db: &Connection, action: &str, id: Option<Uuid>) -> Result<()> {
    if let Some(id) = id {
        let event = match action {
            "reset_password" => Some("admin_reset"),
            "disable" => Some("admin_disable"),
            "enable" => Some("admin_enable"),
            "revoke" | "revoke_session" => Some("admin_revoke"),
            "unlock" => Some("admin_unlock"),
            _ => None,
        };
        if let Some(event) = event {
            security_event(db, id, event, None)?;
        }
    }
    db.execute(
        "INSERT INTO admin_events(action,account_id) VALUES(?1,?2)",
        (action, id.map(|v| v.to_string())),
    )?;
    db.execute(
        "DELETE FROM admin_events WHERE id <
            (SELECT id FROM admin_events ORDER BY id DESC LIMIT 1 OFFSET 199)",
        [],
    )?;
    Ok(())
}

pub(crate) fn open(dir: &Path) -> Result<Connection> {
    ensure!(
        dir.join(DB).is_file(),
        "未找到服务端数据库，请先运行 init 并指定正确的数据目录"
    );
    Ok(Connection::open_with_flags(
        dir.join(DB),
        OpenFlags::SQLITE_OPEN_READ_WRITE,
    )?)
}

pub(crate) fn enabled(db: &Connection) -> Result<bool> {
    Ok(
        db.query_row("SELECT registration FROM config WHERE id=1", [], |row| {
            row.get(0)
        })?,
    )
}

/// Shared by CLI and web administration. SQLite serializes changes with account creation.
pub fn registration(dir: &Path, value: Option<bool>) -> Result<bool> {
    if value.is_some() {
        crate::backup::ensure_live_directory(dir)?;
    }
    let db = open(dir)?;
    if let Some(value) = value {
        db.execute("UPDATE config SET registration=?1 WHERE id=1", [value])?;
    }
    enabled(&db)
}
