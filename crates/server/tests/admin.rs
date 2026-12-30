mod common;

use anyhow::Result;
use common::TestServer;
use dayplify_core::store::digest;
use dayplify_server::{app_with_admin, backup, initialize, registration};
use reqwest::{
    StatusCode,
    blocking::{Client, RequestBuilder, Response},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

const ADMIN: &str = "test-only._~-web-admin-token-123456789";

struct Admin {
    server: TestServer,
    http: Client,
}

impl Admin {
    fn start(dir: &Path) -> Result<Self> {
        Ok(Self {
            server: TestServer::start_router(app_with_admin(dir, ADMIN)?)?,
            http: Client::builder().no_proxy().build()?,
        })
    }

    fn get(&self, path: &str) -> Result<Value> {
        let response = self
            .http
            .get(format!("{}/admin/api/{path}", self.server.url))
            .bearer_auth(ADMIN)
            .send()?;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert_eq!(response.headers()["cache-control"], "no-store");
        Ok(response.json()?)
    }

    fn post(&self, path: &str) -> RequestBuilder {
        self.http
            .post(format!("{}/admin/api/{path}", self.server.url))
            .bearer_auth(ADMIN)
    }

    fn update(&self, path: &str, body: Value) -> Result<()> {
        let reply = self.post(path).json(&body).send()?;
        assert_eq!(reply.status(), StatusCode::NO_CONTENT, "{path}");
        Ok(())
    }

    fn login(&self, username: &str, password: &str) -> Result<Response> {
        Ok(self
            .http
            .post(format!("{}/v1/login", self.server.url))
            .json(&json!({"username": username,"password": password}))
            .send()?)
    }

    fn info(&self, token: &str) -> Result<StatusCode> {
        Ok(self
            .http
            .get(format!("{}/v1/info", self.server.url))
            .bearer_auth(token)
            .send()?
            .status())
    }
}

#[test]
fn web_administration_is_opt_in_and_validates_the_key() -> Result<()> {
    let dir = tempdir()?;
    let (server, _) = common::provision(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    for path in [
        "/admin",
        "/admin/",
        "/admin/mark.svg",
        "/admin/admin.js",
        "/admin/api/overview",
        "/admin/api/events",
    ] {
        let reply = http
            .get(format!("{}{path}", server.url))
            .bearer_auth(ADMIN)
            .send()?;
        assert_eq!(reply.status(), StatusCode::NOT_FOUND);
    }
    drop(server);
    for bad in [
        "",
        &"x".repeat(31),
        &"x".repeat(257),
        &format!("{ADMIN}\n"),
        &format!("{ADMIN} "),
        &format!("{ADMIN}#"),
    ] {
        assert!(app_with_admin(dir.path(), bad).is_err());
    }
    for valid in ["x".repeat(32), "0".repeat(256)] {
        let _ = app_with_admin(dir.path(), &valid)?;
    }
    Ok(())
}

#[test]
fn embedded_assets_are_public_but_contain_no_secrets() -> Result<()> {
    let dir = tempdir()?;
    initialize(dir.path())?;
    let api = Admin::start(dir.path())?;
    let redirect = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(format!("{}/admin", api.server.url))
        .send()?;
    assert_eq!(redirect.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(redirect.headers()["location"], "admin/");
    for (path, mime) in [
        ("/admin", "text/html"),
        ("/admin/mark.svg", "image/svg+xml"),
        ("/admin/admin.js", "text/javascript"),
        ("/admin/admin.css", "text/css"),
    ] {
        let reply = api.http.get(format!("{}{path}", api.server.url)).send()?;
        assert_eq!(reply.status(), StatusCode::OK);
        if path == "/admin" {
            assert_eq!(reply.url().path(), "/admin/");
        }
        let headers = reply.headers();
        assert!(headers["content-type"].to_str()?.starts_with(mime));
        assert_eq!(headers["cache-control"], "no-store");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        let csp = headers["content-security-policy"].to_str()?;
        assert!(csp.contains("frame-ancestors 'none'"));
        assert!(!csp.contains("unsafe-inline"));
        let asset = reply.text()?;
        assert!(!asset.is_empty() && !asset.contains(ADMIN));
        if matches!(mime, "text/html" | "text/javascript") {
            assert!(!asset.contains("/admin/"), "absolute URL in {path}");
        }
    }
    Ok(())
}

#[test]
fn admin_authentication_precedes_body_decoding_and_blocks_other_credentials() -> Result<()> {
    let dir = tempdir()?;
    initialize(dir.path())?;
    let server = TestServer::start_router(app_with_admin(dir.path(), ADMIN)?)?;
    let http = Client::builder().no_proxy().build()?;
    let api = format!("{}/admin/api", server.url);
    let auth = format!("Bearer {ADMIN}");
    for request in [
        http.get(format!("{api}/overview?token={ADMIN}")),
        http.get(format!("{api}/overview"))
            .bearer_auth(format!("{ADMIN}x")),
        http.get(format!("{api}/overview"))
            .header("authorization", &auth)
            .header("authorization", &auth),
        http.post(format!("{api}/registration"))
            .body("invalid payload"),
        http.post(format!("{api}/accounts/invalid/revoke")),
        http.get(format!("{api}/events")),
        http.get(format!("{api}/accounts/invalid")),
        http.post(format!("{api}/accounts")),
        http.post(format!("{api}/accounts/invalid/password")),
        http.post(format!("{api}/accounts/invalid/status")),
        http.post(format!("{api}/accounts/invalid/unlock")),
        http.post(format!("{api}/accounts/invalid/sessions/invalid/revoke")),
        http.get(format!("{}/v1/info", server.url))
            .bearer_auth(ADMIN),
    ] {
        let reply = request.send()?;
        assert_eq!(reply.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(reply.headers()["cache-control"], "no-store");
    }
    let update = || http.post(format!("{api}/registration")).bearer_auth(ADMIN);
    for invalid in [json!({"open":true,"extra":1}), json!({"open":"yes"})] {
        assert_eq!(
            update().json(&invalid).send()?.status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        update().json(&"x".repeat(4096)).send()?.status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    for path in [
        "accounts".to_owned(),
        format!("accounts/{}/password", Uuid::nil()),
    ] {
        let reply = http
            .post(format!("{api}/{path}"))
            .bearer_auth(ADMIN)
            .json(&json!({"password":"sensitive","unexpected":true}))
            .send()?;
        assert_eq!(reply.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(reply.bytes()?.is_empty());
    }
    assert!(!registration(dir.path(), None)?);
    Ok(())
}

#[test]
fn web_admin_controls_registration_and_revokes_one_accounts_sessions() -> Result<()> {
    let dir = tempdir()?;
    let profiles = tempdir()?;
    initialize(dir.path())?;
    let api = Admin::start(dir.path())?;
    let auth = |op, name| api.server.sign_in(profiles.path(), op, name);
    let revoke = |id: &str| api.post(&format!("accounts/{id}/revoke")).send();
    api.update("registration", json!({"open":true}))?;
    let alice = auth("register", "Alice")?;
    let second = auth("login", "alice")?;
    let bob = auth("register", "Bob")?;
    let id = alice["account_id"].as_str().unwrap();
    let user = alice["token"].as_str().unwrap();
    let base = format!("{}/admin/api", api.server.url);
    for request in [
        api.http.get(format!("{base}/overview")),
        api.http.get(format!("{base}/accounts/{id}")),
        api.http.get(format!("{base}/events")),
        api.http
            .post(format!("{base}/registration"))
            .json(&json!({"open":false})),
        api.http.post(format!("{base}/accounts/{id}/revoke")),
    ] {
        assert_eq!(
            request.bearer_auth(user).send()?.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    assert!(registration(dir.path(), None)?);
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute(
        "INSERT INTO sessions(token_hash,account_id,expires) VALUES('expired',?1,0)",
        [id],
    )?;
    let snapshot = api.get("overview")?;
    assert_eq!(snapshot["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(snapshot["registration_open"], true);
    let accounts = snapshot["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 2);
    for (row, account, count) in [(&accounts[0], &alice, 2), (&accounts[1], &bob, 1)] {
        let created = row["created_at"].as_i64().unwrap();
        let login = row["last_login"].as_i64().unwrap();
        assert!(created > 0 && login >= created);
        assert_eq!(
            *row,
            json!({
                "id":account["account_id"],"username":account["username"],"active_sessions":count,
                "created_at":created,"last_login":login,"disabled":false,"locked_until":null
            })
        );
    }
    api.update("registration", json!({"open":false}))?;
    assert!(!registration(dir.path(), None)?);
    assert!(auth("register", "Eve").is_err());
    assert_eq!(revoke("not-a-uuid")?.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        revoke(&Uuid::nil().to_string())?.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(revoke(id)?.status(), StatusCode::NO_CONTENT);
    assert_eq!(api.info(user)?, StatusCode::UNAUTHORIZED);
    assert_eq!(
        api.info(second["token"].as_str().unwrap())?,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(api.info(bob["token"].as_str().unwrap())?, StatusCode::OK);
    let after = api.get("overview")?;
    assert_eq!(after["registration_open"], false);
    assert_eq!(after["accounts"][0]["active_sessions"], 0);
    assert_eq!(auth("login", "Alice")?["account_id"], id);
    Ok(())
}

#[test]
fn admin_provisioning_and_password_recovery_work_with_registration_closed() -> Result<()> {
    let dir = tempdir()?;
    initialize(dir.path())?;
    let api = Admin::start(dir.path())?;
    let create = |name: &str, password: &str| {
        api.post("accounts")
            .json(&json!({"username":name,"password":password}))
            .send()
    };
    assert_eq!(
        create("!bad", "temporary")?.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(create("Mia", "short")?.status(), StatusCode::BAD_REQUEST);
    let created = create("Mia", "temporary")?;
    assert_eq!(created.status(), StatusCode::CREATED);
    assert!(created.bytes()?.is_empty());
    assert_eq!(create("mia", "temporary")?.status(), StatusCode::CONFLICT);
    assert!(!registration(dir.path(), None)?);
    let initial = api.get("overview")?;
    assert_eq!(initial["accounts"].as_array().unwrap().len(), 1);
    let row = &initial["accounts"][0];
    assert!(row["created_at"].is_i64());
    assert_eq!(row["last_login"], Value::Null);
    assert_eq!(row["active_sessions"], 0);
    let id = row["id"].as_str().unwrap();

    // Set a deterministic future retry time instead of waiting for repeated failures.
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute(
        "UPDATE accounts SET failures=6,retry_at=unixepoch()+3600 WHERE id=?1",
        [id],
    )?;
    assert!(api.get("overview")?["accounts"][0]["locked_until"].is_i64());
    assert_eq!(
        api.login("Mia", "temporary")?.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        api.post(&format!("accounts/{id}/unlock")).send()?.status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        api.get("overview")?["accounts"][0]["locked_until"],
        Value::Null
    );
    let first: Value = api.login("Mia", "temporary")?.error_for_status()?.json()?;
    let token = first["token"].as_str().unwrap();
    let details = api.get(&format!("accounts/{id}"))?;
    assert_eq!(details["sessions"][0].get("platform"), Some(&Value::Null));
    let reset = |password: &str| {
        api.post(&format!("accounts/{id}/password"))
            .json(&json!({"password":password}))
            .send()
    };
    assert_eq!(reset("short")?.status(), StatusCode::BAD_REQUEST);
    assert_eq!(api.info(token)?, StatusCode::OK);
    assert_eq!(reset("new-password")?.status(), StatusCode::NO_CONTENT);
    assert_eq!(api.info(token)?, StatusCode::UNAUTHORIZED);
    assert_eq!(
        api.login("Mia", "temporary")?.status(),
        StatusCode::UNAUTHORIZED
    );
    let second: Value = api
        .login("Mia", "new-password")?
        .error_for_status()?
        .json()?;
    assert_eq!(second["account_id"], id);

    // Only successful administrative actions should be logged, without credentials.
    let events = api.get("events")?;
    let events = events["events"].as_array().unwrap();
    assert_eq!(events.len(), 3);
    for (event, action) in events.iter().zip(["reset_password", "unlock", "create"]) {
        let at = event["at"].as_i64().unwrap();
        assert_eq!(*event, json!({"at":at,"action":action,"username":"Mia"}));
    }
    Ok(())
}

#[test]
fn disabled_accounts_stay_disabled_after_reset_and_restore() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    initialize(&dir)?;
    registration(&dir, Some(true))?;
    let api = Admin::start(&dir)?;
    let account = api
        .server
        .sign_in(&root.path().join("profiles"), "register", "Owner")?;
    let id = account["account_id"].as_str().unwrap();
    let token = account["token"].as_str().unwrap();
    let status = format!("accounts/{id}/status");
    api.update(&status, json!({"disabled":true}))?;
    let row = &api.get("overview")?["accounts"][0];
    assert_eq!(row["disabled"], true);
    assert_eq!(row["active_sessions"], 0);
    assert_eq!(api.info(token)?, StatusCode::UNAUTHORIZED);
    assert_eq!(
        api.login("Owner", "temporary-test-password")?.status(),
        StatusCode::UNAUTHORIZED
    );
    api.update(
        &format!("accounts/{id}/password"),
        json!({"password":"updated-password"}),
    )?;
    assert_eq!(
        api.login("Owner", "updated-password")?.status(),
        StatusCode::UNAUTHORIZED
    );
    drop(api);

    let snapshot = root.path().join("snapshot");
    let restored = root.path().join("restored");
    backup::create(&dir, &snapshot)?;
    backup::restore(&snapshot, &restored)?;
    let api = Admin::start(&restored)?;
    let state = api.get("overview")?;
    assert_eq!(state["registration_open"], false);
    assert_eq!(state["accounts"][0]["disabled"], true);
    assert_eq!(
        api.login("Owner", "updated-password")?.status(),
        StatusCode::UNAUTHORIZED
    );
    api.update(&status, json!({"disabled":false}))?;
    assert_eq!(api.info(token)?, StatusCode::UNAUTHORIZED);
    let login: Value = api
        .login("Owner", "updated-password")?
        .error_for_status()?
        .json()?;
    assert_eq!(login["account_id"], id);
    assert_eq!(api.info(login["token"].as_str().unwrap())?, StatusCode::OK);
    Ok(())
}

#[test]
fn details_expose_only_aggregate_storage_and_allow_revoking_one_scoped_session() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let profiles = root.path().join("profiles");
    initialize(&dir)?;
    registration(&dir, Some(true))?;
    let api = Admin::start(&dir)?;
    let alice = api.server.sign_in(&profiles, "register", "Alice")?;
    let id = alice["account_id"].as_str().unwrap();
    let token = alice["token"].as_str().unwrap();
    let data = "private data";
    api.http
        .put(format!(
            "{}/v1/files/{}",
            api.server.url,
            digest(data.as_bytes())
        ))
        .bearer_auth(token)
        .body(data)
        .send()?
        .error_for_status()?;
    let path = format!("accounts/{id}");
    let details = api.get(&path)?;
    let storage = &details["storage"];
    let bytes = storage["database_bytes"].as_u64().unwrap();
    assert!(bytes > 0);
    let session = &details["sessions"][0];
    let sid = Uuid::parse_str(session["id"].as_str().unwrap())?;
    let issued = session["issued_at"].as_i64().unwrap();
    let expires = session["expires"].as_i64().unwrap();
    assert!(expires > issued && issued > 0);
    let platform = match std::env::consts::OS {
        os @ ("windows" | "android" | "ios" | "macos" | "linux") => Some(os),
        _ => None,
    };
    assert_eq!(
        details,
        json!({
            "storage":{"database_bytes":bytes,"attachment_bytes":data.len(),"attachment_count":1},
            "sessions":[{"id":sid,"issued_at":issued,"expires":expires,"platform":platform}]
        })
    );
    assert_eq!(api.info(&sid.to_string())?, StatusCode::UNAUTHORIZED);
    let other = api.server.sign_in(&profiles, "login", "Alice")?;
    let bob = api.server.sign_in(&profiles, "register", "Bob")?;
    let bob_id = bob["account_id"].as_str().unwrap();
    assert_eq!(
        api.get(&format!("accounts/{bob_id}"))?["storage"]["attachment_count"],
        0
    );
    let revoke = |owner: &str, session: Uuid| {
        api.post(&format!("accounts/{owner}/sessions/{session}/revoke"))
            .send()
    };
    assert_eq!(revoke(bob_id, sid)?.status(), StatusCode::NOT_FOUND);
    assert_eq!(api.info(token)?, StatusCode::OK);
    assert_eq!(revoke(id, sid)?.status(), StatusCode::NO_CONTENT);
    assert_eq!(revoke(id, sid)?.status(), StatusCode::NOT_FOUND);
    assert_eq!(api.info(token)?, StatusCode::UNAUTHORIZED);
    assert_eq!(api.info(other["token"].as_str().unwrap())?, StatusCode::OK);
    assert_eq!(api.info(bob["token"].as_str().unwrap())?, StatusCode::OK);

    let remaining = api.get(&path)?;
    assert_eq!(remaining["sessions"].as_array().unwrap().len(), 1);
    let sid = Uuid::parse_str(remaining["sessions"][0]["id"].as_str().unwrap())?;
    let db = Connection::open(dir.join("accounts.db"))?;
    db.execute("UPDATE sessions SET expires=0 WHERE account_id=?1", [id])?;
    assert_eq!(revoke(id, sid)?.status(), StatusCode::NOT_FOUND);
    assert_eq!(api.get(&path)?["sessions"], json!([]));
    let events = api.get("events")?;
    assert_eq!(events["events"].as_array().unwrap().len(), 1);
    assert_eq!(events["events"][0]["action"], "revoke_session");
    assert_eq!(events["events"][0]["username"], "Alice");
    Ok(())
}

#[test]
fn upgrading_legacy_db_preserves_live_sessions_without_inventing_dates() -> Result<()> {
    let dir = tempdir()?;
    let (server, account) = common::provision(dir.path())?;
    drop(server);
    let token = account["token"].as_str().unwrap();
    let id = account["account_id"].as_str().unwrap();
    let path = format!("accounts/{id}");
    // Rebuild the previous schema using a real workspace, session and password hash.
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute_batch(
        "PRAGMA user_version=0;
         DROP TABLE security_events;
         DROP TABLE admin_events;
         ALTER TABLE accounts RENAME TO current_accounts;
         ALTER TABLE sessions RENAME TO current_sessions;
         CREATE TABLE accounts(
            id TEXT PRIMARY KEY NOT NULL, username TEXT NOT NULL COLLATE NOCASE UNIQUE,
            password_hash TEXT NOT NULL, failures INTEGER NOT NULL DEFAULT 0, retry_at INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE sessions(
            token_hash TEXT PRIMARY KEY NOT NULL, account_id TEXT NOT NULL REFERENCES accounts(id),
            expires INTEGER NOT NULL);
         INSERT INTO accounts SELECT id,username,password_hash,failures,retry_at FROM current_accounts;
         INSERT INTO sessions SELECT token_hash,account_id,expires FROM current_sessions;
         DROP TABLE current_sessions;
         DROP TABLE current_accounts;
         CREATE INDEX expiry ON sessions(expires);"
    )?;
    drop(db);
    // The upgrade must also run on a server whose administrator has not enabled the UI.
    let server = TestServer::start(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    http.get(format!("{}/v1/info", server.url))
        .bearer_auth(token)
        .send()?
        .error_for_status()?;
    drop(server);
    let api = Admin::start(dir.path())?;
    let state = api.get("overview")?;
    assert_eq!(state["registration_open"], true);
    assert_eq!(
        state["accounts"][0],
        json!({
            "id":id,"username":"Owner","disabled":false,"locked_until":null,
            "active_sessions":1,"created_at":null,"last_login":null
        })
    );
    let details = api.get(&path)?;
    let sid = Uuid::parse_str(details["sessions"][0]["id"].as_str().unwrap())?;
    assert!(details["sessions"][0].get("issued_at").unwrap().is_null());
    assert_eq!(details["sessions"][0].get("platform"), Some(&Value::Null));
    drop(api);
    let api = Admin::start(dir.path())?;
    assert_eq!(api.get(&path)?["sessions"][0]["id"], sid.to_string());
    assert_eq!(api.info(token)?, StatusCode::OK);
    let login = api
        .login("Owner", "temporary-test-password")?
        .error_for_status()?;
    assert_eq!(login.json::<Value>()?["account_id"], id);
    assert!(api.get("overview")?["accounts"][0]["last_login"].is_i64());
    Ok(())
}

#[test]
fn admin_history_is_bounded_and_failed_audit_writes_cannot_change_registration() -> Result<()> {
    let dir = tempdir()?;
    initialize(dir.path())?;
    let api = Admin::start(dir.path())?;
    let db = Connection::open(dir.path().join("accounts.db"))?;
    db.execute_batch(
        "WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM numbers WHERE n<200)
         INSERT INTO admin_events(action) SELECT 'registration_closed' FROM numbers;",
    )?;
    let update = |open: bool| api.post("registration").json(&json!({"open":open})).send();
    assert_eq!(update(true)?.status(), StatusCode::NO_CONTENT);
    let history = api.get("events")?;
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 200);
    assert_eq!(events[0]["action"], "registration_open");
    assert_eq!(events[0]["username"], Value::Null);
    let retained: i64 = db.query_row("SELECT count(*) FROM admin_events", [], |r| r.get(0))?;
    assert_eq!(retained, 200);
    db.execute_batch(
        "CREATE TRIGGER block_audit BEFORE INSERT ON admin_events
         BEGIN SELECT RAISE(ABORT,'simulated unavailable audit log'); END;",
    )?;
    assert_eq!(update(false)?.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(registration(dir.path(), None)?);
    assert_eq!(api.get("events")?, history);
    Ok(())
}
