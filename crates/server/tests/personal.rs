mod common;

use anyhow::Result;
use common::TestServer;
use dayplify_core::store::digest;
use dayplify_server::{Limits, configured_app, initialize, registration};
use reqwest::{
    StatusCode as Code,
    blocking::{Client, RequestBuilder, Response},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::tempdir;

const ADMIN: &str = "admin-test-personal-0000000000000000";
const MONITOR: &str = "monitor-test-personal-00000000000000";
const PASSWORD: &str = "temporary-test-password";

struct Site {
    http: Client,
    server: TestServer,
}
impl Site {
    fn new(server: TestServer) -> Result<Self> {
        Ok(Self {
            http: Client::builder().no_proxy().build()?,
            server,
        })
    }
    fn get(&self, path: &str, token: &str) -> RequestBuilder {
        self.http
            .get(format!("{}{path}", self.server.url))
            .bearer_auth(token)
    }
    fn post(&self, path: &str, token: &str) -> RequestBuilder {
        self.http
            .post(format!("{}{path}", self.server.url))
            .bearer_auth(token)
    }
    fn sign_in(&self, path: &str, name: &str, pw: &str) -> Result<Response> {
        Ok(self
            .http
            .post(format!("{}{path}", self.server.url))
            .header("x-dayplify-platform", "android")
            .json(&json!({"username":name,"password":pw}))
            .send()?)
    }
    fn profile(&self, token: &str) -> Result<Value> {
        let response = self.get("/v1/me", token).send()?.error_for_status()?;
        assert_eq!(response.headers()["cache-control"], "no-store");
        let body = response.text()?;
        for secret in [
            token,
            &digest(token.as_bytes()),
            "token_hash",
            "password_hash",
            PASSWORD,
        ] {
            assert!(!body.contains(secret));
        }
        Ok(serde_json::from_str(&body)?)
    }
}

#[test]
fn portal_is_independent_and_cannot_read_sync_data_or_cross_accounts() -> Result<()> {
    let dir = tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    let site = Site::new(server)?;
    for path in [
        "/account",
        "/account/account.css",
        "/account/account.js",
        "/account/mark.svg",
    ] {
        let response = site
            .http
            .get(format!("{}{path}", site.server.url))
            .send()?
            .error_for_status()?;
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert!(
            response.headers()["content-security-policy"]
                .to_str()?
                .contains("frame-ancestors 'none'")
        );
        assert!(!response.bytes()?.is_empty());
    }
    assert_eq!(site.get("/admin/", ADMIN).send()?.status(), Code::NOT_FOUND);
    assert_eq!(
        site.get("/metrics", MONITOR).send()?.status(),
        Code::NOT_FOUND
    );
    let native = owner["token"].as_str().unwrap();
    let other: Value = site
        .sign_in("/v1/register", "Other", PASSWORD)?
        .error_for_status()?
        .json()?;
    let other = other["token"].as_str().unwrap();
    let other_profile = site.profile(other)?;
    registration(dir.path(), Some(false))?;
    let web: Value = site
        .sign_in("/v1/me/login", "owner", PASSWORD)?
        .error_for_status()?
        .json()?;
    let web = web["token"].as_str().unwrap();
    for request in [
        site.get("/v1/info", web),
        site.get("/v1/files/invalid", web),
        site.post("/v1/sync", web).json(&json!({})),
        site.get("/v1/me", ADMIN),
        site.get("/v1/me", web)
            .header("authorization", format!("Bearer {other}")),
        site.http
            .get(format!("{}/v1/me?token={web}", site.server.url)),
    ] {
        assert_eq!(request.send()?.status(), Code::UNAUTHORIZED);
    }
    let me = site.profile(web)?;
    assert_eq!(me["username"], "Owner");
    assert_eq!(me["events"].as_array().unwrap().len(), 2);
    assert_eq!(me["events"][1]["action"], "register");
    let sessions = me["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0]["platform"], "web");
    assert_eq!(sessions[0]["current"], true);
    assert_eq!(
        sessions[0]["expires"].as_i64().unwrap() - sessions[0]["issued_at"].as_i64().unwrap(),
        1800
    );
    assert_eq!(sessions[1]["current"], false);
    assert_eq!(
        site.profile(native)?["sessions"][0]["id"],
        sessions[1]["id"]
    );
    let revoke = |id: &Value| {
        site.post(
            &format!("/v1/me/sessions/{}/revoke", id.as_str().unwrap()),
            web,
        )
        .send()
    };
    assert_eq!(
        revoke(&other_profile["sessions"][0]["id"])?.status(),
        Code::NOT_FOUND
    );
    assert_eq!(revoke(&sessions[0]["id"])?.status(), Code::NOT_FOUND);
    assert_eq!(revoke(&sessions[1]["id"])?.status(), Code::NO_CONTENT);
    assert_eq!(
        site.get("/v1/me", native).send()?.status(),
        Code::UNAUTHORIZED
    );
    assert_eq!(site.profile(other)?, other_profile);
    let new_session: Value = site.sign_in("/v1/login", "Owner", PASSWORD)?.json()?;
    assert_eq!(
        site.post("/v1/me/sessions/revoke-others", web)
            .send()?
            .status(),
        Code::NO_CONTENT
    );
    assert_eq!(
        site.get("/v1/info", new_session["token"].as_str().unwrap())
            .send()?
            .status(),
        Code::UNAUTHORIZED
    );
    assert_eq!(site.profile(web)?["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(
        site.post("/v1/logout", web).send()?.status(),
        Code::NO_CONTENT
    );
    assert_eq!(site.get("/v1/me", web).send()?.status(), Code::UNAUTHORIZED);
    assert_eq!(site.profile(other)?, other_profile);
    Ok(())
}

#[test]
fn a_revoked_password_change_cannot_lock_the_account() -> Result<()> {
    let dir = tempdir()?;
    initialize(dir.path())?;
    registration(dir.path(), Some(true))?;
    let site = Site::new(TestServer::start_router(configured_app(
        dir.path(),
        None,
        Some(MONITOR),
        Limits::default(),
    )?)?)?;
    let owner: Value = site
        .sign_in("/v1/register", "Owner", PASSWORD)?
        .error_for_status()?
        .json()?;
    let token = owner["token"].as_str().unwrap();
    let mut db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute("UPDATE accounts SET failures=7", [])?;

    // Hold the writer lock while the HTTP worker authenticates against the
    // old committed session. Commit revocation before it can record a failure.
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute("DELETE FROM sessions", [])?;
    let reply = std::thread::scope(|scope| -> Result<Response> {
        let change = scope.spawn(|| {
            site.post("/v1/me/password", token)
                .json(&json!({"current_password":"incorrect","new_password":"replacement"}))
                .send()
        });
        let start = std::time::Instant::now();
        loop {
            let metrics = site
                .get("/metrics", MONITOR)
                .send()?
                .error_for_status()?
                .text()?;
            if metrics.contains("dayplify_password_workers_busy 1\n") {
                break;
            }
            assert!(!change.is_finished() && start.elapsed().as_secs() < 5);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        tx.commit()?;
        Ok(change.join().unwrap()?)
    })?;
    assert_eq!(reply.status(), Code::UNAUTHORIZED);
    let status: (i64, i64) = db.query_row("SELECT failures,retry_at FROM accounts", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    assert_eq!(status, (7, 0));
    Ok(())
}

#[test]
fn password_change_checks_old_secret_and_ends_other_sessions_atomically() -> Result<()> {
    let dir = tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    let site = Site::new(server)?;
    let native = owner["token"].as_str().unwrap();
    let web: Value = site.sign_in("/v1/me/login", "Owner", PASSWORD)?.json()?;
    let web = web["token"].as_str().unwrap();
    let change = |old: &str, new: &str| {
        site.post("/v1/me/password", web)
            .json(&json!({"current_password":old,"new_password":new}))
            .send()
    };
    let new = "updated-test-password";
    let invalid = site
        .post("/v1/me/password", web)
        .json(&json!({"current_password":PASSWORD,"new_password":new,"account_id":"fake"}))
        .send()?;
    assert_eq!(invalid.status(), Code::UNPROCESSABLE_ENTITY);
    assert!(invalid.bytes()?.is_empty());
    assert_eq!(change(PASSWORD, "short")?.status(), Code::BAD_REQUEST);
    assert_eq!(change(PASSWORD, PASSWORD)?.status(), Code::BAD_REQUEST);
    assert_eq!(change("incorrect", new)?.status(), Code::FORBIDDEN);
    assert_eq!(site.profile(web)?["events"][0]["action"], "login_failed");
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute_batch("UPDATE accounts SET retry_at=unixepoch()+600")?;
    assert_eq!(change(PASSWORD, new)?.status(), Code::TOO_MANY_REQUESTS);
    db.execute_batch(
        "UPDATE accounts SET retry_at=0;
        CREATE TRIGGER stop_audit BEFORE INSERT ON security_events
        BEGIN SELECT RAISE(ABORT,'unavailable'); END;",
    )?;
    assert_eq!(change(PASSWORD, new)?.status(), Code::INTERNAL_SERVER_ERROR);
    assert_eq!(site.get("/v1/info", native).send()?.status(), Code::OK);
    db.execute_batch("DROP TRIGGER stop_audit;")?;
    assert_eq!(change(PASSWORD, new)?.status(), Code::NO_CONTENT);
    let me = site.profile(web)?;
    assert_eq!(me["events"][0]["action"], "change_password");
    assert_eq!(me["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(
        site.get("/v1/info", native).send()?.status(),
        Code::UNAUTHORIZED
    );
    assert_eq!(
        site.sign_in("/v1/login", "Owner", PASSWORD)?.status(),
        Code::UNAUTHORIZED
    );
    assert_eq!(site.sign_in("/v1/login", "Owner", new)?.status(), Code::OK);
    Ok(())
}

#[test]
fn migration_activity_expiry_and_bounded_history() -> Result<()> {
    let dir = tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    let token = owner["token"].as_str().unwrap();
    drop(server);
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute_batch(
        "DROP TABLE security_events; DROP INDEX account_status;
        ALTER TABLE sessions DROP COLUMN last_active; ALTER TABLE sessions DROP COLUMN portal;
        PRAGMA user_version=1;",
    )?;
    let site = Site::new(TestServer::start_router(dayplify_server::app_with_admin(
        dir.path(),
        ADMIN,
    )?)?)?;
    let first = site.profile(token)?;
    assert!(first["sessions"][0]["last_active"].is_i64());
    assert_eq!(first["events"], json!([]));
    db.execute_batch("UPDATE sessions SET last_active=unixepoch()-60")?;
    let recorded: i64 = db.query_row("SELECT last_active FROM sessions", [], |r| r.get(0))?;
    assert_eq!(site.profile(token)?["sessions"][0]["last_active"], recorded);
    db.execute_batch(
        "UPDATE sessions SET last_active=unixepoch()-600;
        WITH RECURSIVE n(v) AS (SELECT 1 UNION ALL SELECT v+1 FROM n WHERE v<50)
        INSERT INTO security_events(account_id,action) SELECT id,'login' FROM accounts,n;",
    )?;
    assert!(
        site.profile(token)?["sessions"][0]["last_active"]
            .as_i64()
            .unwrap()
            > recorded
    );
    let id = owner["account_id"].as_str().unwrap();
    assert_eq!(
        site.post(&format!("/admin/api/accounts/{id}/unlock"), ADMIN)
            .send()?
            .status(),
        Code::NO_CONTENT
    );
    let events = site.profile(token)?["events"].clone();
    assert_eq!(events[0]["action"], "admin_unlock");
    assert_eq!(events.as_array().unwrap().len(), 50);
    assert_eq!(
        db.query_row("SELECT count(*) FROM security_events", [], |r| r
            .get::<_, u64>(0))?,
        50
    );
    db.execute("UPDATE sessions SET expires=unixepoch()-1", [])?;
    assert_eq!(
        site.get("/v1/me", token).send()?.status(),
        Code::UNAUTHORIZED
    );
    assert_eq!(
        site.post("/v1/me/sessions/revoke-others", token)
            .send()?
            .status(),
        Code::UNAUTHORIZED
    );
    Ok(())
}

#[test]
fn instance_quota_and_metrics_use_separate_credentials() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path();
    initialize(path)?;
    registration(path, Some(true))?;
    let limits = Limits {
        max_accounts: Some(1),
        password_workers: 2,
        transfer_workers: 1,
    };
    for invalid in [
        Limits {
            max_accounts: Some(0),
            ..limits
        },
        Limits {
            password_workers: 0,
            ..limits
        },
        Limits {
            transfer_workers: 257,
            ..limits
        },
    ] {
        assert!(configured_app(path, None, None, invalid).is_err());
    }
    for invalid in [ADMIN, "short"] {
        assert!(configured_app(path, Some(ADMIN), Some(invalid), limits).is_err());
    }
    let site = Site::new(TestServer::start_router(configured_app(
        path,
        Some(ADMIN),
        Some(MONITOR),
        limits,
    )?)?)?;
    let statuses = std::thread::scope(|scope| -> Result<Vec<_>> {
        let run = |name: &str| -> Result<Code> {
            Ok(site.sign_in("/v1/register", name, PASSWORD)?.status())
        };
        let j = scope.spawn(move || run("FirstUser"));
        let second = run("SecondUser")?;
        Ok(vec![j.join().unwrap()?, second])
    })?;
    assert!(statuses.contains(&Code::OK));
    assert!(statuses.contains(&Code::INSUFFICIENT_STORAGE));
    let username = if statuses[0] == Code::OK {
        "FirstUser"
    } else {
        "SecondUser"
    };
    let reply = site
        .post("/admin/api/accounts", ADMIN)
        .json(&json!({"username":"Another","password":PASSWORD}))
        .send()?;
    assert_eq!(reply.status(), Code::INSUFFICIENT_STORAGE);
    let login: Value = site
        .sign_in("/v1/login", username, PASSWORD)?
        .error_for_status()?
        .json()?;
    for request in [
        site.get("/admin/api/overview", MONITOR),
        site.get("/metrics", ADMIN),
        site.get("/metrics", login["token"].as_str().unwrap()),
        site.get("/v1/me", MONITOR),
    ] {
        assert_eq!(request.send()?.status(), Code::UNAUTHORIZED);
    }
    let metrics = site
        .get("/metrics", MONITOR)
        .send()?
        .error_for_status()?
        .text()?;
    for expected in [
        "dayplify_accounts 1\n",
        "dayplify_active_sessions 2\n",
        "dayplify_http_5xx_total 2\n",
    ] {
        assert!(metrics.contains(expected));
    }
    for secret in [
        ADMIN,
        MONITOR,
        username,
        login["account_id"].as_str().unwrap(),
        login["token"].as_str().unwrap(),
    ] {
        assert!(!metrics.contains(secret));
    }
    let profiles = tempdir()?;
    let error = site
        .server
        .sign_in(profiles.path(), "register", "ThirdUser")
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "This server has reached its account limit."
    );
    assert_eq!(std::fs::read_dir(profiles.path())?.count(), 0);
    Ok(())
}
