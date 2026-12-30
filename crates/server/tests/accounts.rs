mod common;

use anyhow::Result;
use dayplify_core::{bridge::execute, model::Entity::Task, store::Store, sync::Remote};
use dayplify_server::{backup, registration};
use reqwest::{StatusCode, blocking::Client};
use serde_json::{Value, json};
use std::path::Path;
use tempfile::tempdir;

fn remote(account: &Value) -> Result<Remote> {
    Remote::new(
        account["url"].as_str().unwrap(),
        account["token"].as_str().unwrap(),
    )
}

fn local(profiles: &Path, account: &Value) -> Result<Store> {
    Store::open(profiles.join(account["profile"].as_str().unwrap()))
}

#[test]
fn local_profile_failure_revokes_only_the_new_login() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("server");
    let (server, prior) = common::provision(&dir)?;
    let blocked = root.path().join("not-a-directory");
    std::fs::write(&blocked, "existing file")?;
    assert!(server.sign_in(&blocked, "login", "Owner").is_err());
    assert_eq!(std::fs::read_to_string(blocked)?, "existing file");
    remote(&prior)?.check()?;
    let db = rusqlite::Connection::open(dir.join("accounts.db"))?;
    let sessions: i64 = db.query_row("SELECT count(*) FROM sessions", [], |row| row.get(0))?;
    assert_eq!(sessions, 1);
    Ok(())
}

#[test]
fn a_failed_registration_commit_leaves_no_unowned_workspace() -> Result<()> {
    let dir = tempdir()?;
    let (server, prior) = common::provision(dir.path())?;
    let db = rusqlite::Connection::open(dir.path().join("accounts.db"))?;
    // Fail COMMIT only, after the temporary workspace has been renamed.
    db.execute_batch(
        "CREATE TABLE deferred_check(owner TEXT REFERENCES accounts(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER fail_commit AFTER INSERT ON accounts
         BEGIN INSERT INTO deferred_check VALUES('missing-owner'); END;",
    )?;
    let response = Client::builder()
        .no_proxy()
        .build()?
        .post(format!("{}/v1/register", server.url))
        .json(&json!({"username":"Bob","password":"temporary-password"}))
        .send()?;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let count: usize = db.query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))?;
    assert_eq!(count, 1);
    assert_eq!(std::fs::read_dir(dir.path().join("users"))?.count(), 1);
    remote(&prior)?.check()?;
    Ok(())
}

#[test]
fn revoking_a_session_during_an_upload_prevents_the_write() -> Result<()> {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpStream,
        time::Duration,
    };

    let root = tempdir()?;
    let (server, session) = common::provision(root.path())?;
    let token = session["token"].as_str().unwrap();
    let address = server.url.strip_prefix("http://").unwrap();
    let data = b"pending attachment";
    let hash = dayplify_core::store::digest(data);
    let mut socket = TcpStream::connect(address)?;
    socket.set_read_timeout(Some(Duration::from_secs(10)))?;
    // A 100 response confirms that the bearer was accepted and the handler
    // is waiting for the body. No timing assumptions about worker threads.
    write!(
        socket,
        "PUT /v1/files/{hash} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Expect: 100-continue\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        data.len()
    )?;
    let mut replies = BufReader::new(&mut socket).lines();
    assert_eq!(replies.next().unwrap()?, "HTTP/1.1 100 Continue");
    assert_eq!(replies.next().unwrap()?, "");
    remote(&session)?.logout()?;
    socket.write_all(data)?;
    let status = BufReader::new(socket).lines().next().unwrap()?;
    assert!(status.starts_with("HTTP/1.1 401 "), "{status}");
    let files = root
        .path()
        .join("users")
        .join(session["account_id"].as_str().unwrap())
        .join("files");
    assert!(!files.join(hash).exists());
    Ok(())
}

#[test]
fn a_download_occupies_a_transfer_slot_until_the_body_is_released() -> Result<()> {
    use axum::{
        http::Uri,
        middleware::map_response,
        response::{IntoResponse, Response},
    };
    use dayplify_server::{Limits, configured_app, initialize};

    let dir = tempdir()?;
    initialize(dir.path())?;
    registration(dir.path(), Some(true))?;
    let limits = Limits {
        transfer_workers: 1,
        ..Limits::default()
    };
    // Hold the body just outside the router, independent of TCP buffer sizes.
    let (send, receive) = std::sync::mpsc::channel();
    let router = configured_app(dir.path(), None, None, limits)?.layer(map_response(
        move |uri: Uri, response: Response| {
            if uri.path().starts_with("/v1/files/") && response.status() == StatusCode::OK {
                send.send(response.into_body()).unwrap();
                return std::future::ready(StatusCode::ACCEPTED.into_response());
            }
            std::future::ready(response)
        },
    ));
    let server = common::TestServer::start_router(router)?;
    let session = server.sign_in(tempdir()?.path(), "register", "Owner")?;
    let token = session["token"].as_str().unwrap();
    let http = Client::builder().no_proxy().build()?;
    let data = "invoice";
    let hash = dayplify_core::store::digest(data.as_bytes());
    let url = format!("{}/v1/files/{hash}", server.url);
    let upload = || http.put(&url).bearer_auth(token).body(data).send();
    upload()?.error_for_status()?;
    let download = http.get(&url).bearer_auth(token).send()?;
    assert_eq!(download.status(), StatusCode::ACCEPTED);
    let held = receive.try_recv()?;
    assert_eq!(upload()?.status(), StatusCode::TOO_MANY_REQUESTS);
    drop(held);
    assert_eq!(upload()?.status(), StatusCode::NO_CONTENT);
    Ok(())
}

#[test]
fn workspace_storage_faults_are_distinct_from_invalid_input_or_missing_files() -> Result<()> {
    let dir = tempdir()?;
    let (server, session) = common::provision(dir.path())?;
    let token = session["token"].as_str().unwrap();
    let workspace = dir
        .path()
        .join("users")
        .join(session["account_id"].as_str().unwrap());
    let http = Client::builder().no_proxy().build()?;
    let data = "invoice";
    let hash = dayplify_core::store::digest(data.as_bytes());
    let url = format!("{}/v1/files/{hash}", server.url);
    let read = || http.get(&url).bearer_auth(token).send();
    let write = |data: &'static str| http.put(&url).bearer_auth(token).body(data).send();
    assert_eq!(read()?.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        write("different")?.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    write(data)?.error_for_status()?;
    std::fs::write(workspace.join("files").join(&hash), b"damaged")?;
    assert_eq!(read()?.status(), StatusCode::INTERNAL_SERVER_ERROR);
    write(data)?.error_for_status()?;
    assert_eq!(read()?.text()?, data);

    let mut store = Store::open(&workspace)?;
    let id = store.identity()?;
    let sync = |after: i64| {
        http.post(format!("{}/v1/sync", server.url))
            .bearer_auth(token)
            .json(&json!({"instance":id,"generation":id,"after":after,"push":[]}))
            .send()
    };
    assert_eq!(sync(-1)?.status(), StatusCode::UNPROCESSABLE_ENTITY);
    store.edit(
        Task,
        None,
        serde_json::from_value(json!({"title":"Invoice"}))?,
    )?;
    store.db.execute("UPDATE events SET body='invalid'", [])?;
    assert_eq!(sync(0)?.status(), StatusCode::INTERNAL_SERVER_ERROR);
    Ok(())
}

#[test]
fn health_checks_the_account_database_without_revealing_its_contents() -> Result<()> {
    let dir = tempdir()?;
    dayplify_server::initialize(dir.path())?;
    let server = common::TestServer::start(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    let health = || http.get(format!("{}/healthz", server.url)).send();
    let ready = health()?;
    assert_eq!(ready.status(), StatusCode::OK);
    assert_eq!(ready.headers()["cache-control"], "no-store");
    assert_eq!(ready.text()?, "ok");
    let db = dir.path().join("accounts.db");
    std::fs::rename(&db, dir.path().join("unavailable"))?;
    let unavailable = health()?;
    assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(unavailable.bytes()?.is_empty() && !db.exists());
    Ok(())
}

#[test]
fn registration_rules_are_enforced_by_the_server_after_restart() -> Result<()> {
    let dir = tempdir()?;
    dayplify_server::initialize(dir.path())?;
    registration(dir.path(), Some(true))?;
    let http = Client::builder().no_proxy().build()?;
    let request = |server: &common::TestServer, username: &str, password: &str| {
        http.post(format!("{}/v1/register", server.url))
            .json(&json!({"username": username, "password": password}))
            .send()
    };
    let server = common::TestServer::start(dir.path())?;
    for (name, password) in [("../alice", "temporary"), ("alice", "short")] {
        assert_eq!(
            request(&server, name, password)?.status(),
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        request(&server, "Alice", "temporary")?.status(),
        StatusCode::OK
    );
    registration(dir.path(), Some(false))?;
    drop(server);
    let restarted = common::TestServer::start(dir.path())?;
    assert_eq!(
        request(&restarted, "Bob", "temporary")?.status(),
        StatusCode::FORBIDDEN
    );
    Ok(())
}

#[test]
fn live_registration_policy_credentials_and_per_device_sessions() -> Result<()> {
    let dir = tempdir()?;
    let profiles = tempdir()?;
    dayplify_server::initialize(dir.path())?;
    let server = common::TestServer::start(dir.path())?;
    let auth = |op, name| server.sign_in(profiles.path(), op, name);
    assert!(!registration(dir.path(), None)?);
    assert_eq!(
        auth("register", "alice").unwrap_err().to_string(),
        "Registration is closed on this server."
    );
    assert!(registration(dir.path(), Some(true))?);
    for name in ["../bob", "", "ab", "a b", "name@place"] {
        assert!(auth("register", name).is_err());
    }
    assert!(std::fs::read_dir(profiles.path())?.next().is_none());
    let first = auth("register", "Alice")?;
    assert_eq!(
        auth("register", "aLICE").unwrap_err().to_string(),
        "That username is already taken."
    );
    assert!(!registration(dir.path(), Some(false))?);
    assert!(auth("register", "bob").is_err());
    assert!(
        execute(json!({"root":profiles.path(),"op":"login","url":server.url,
        "username":"Alice","password":"incorrect!"}))
        .is_err()
    );
    let second = auth("login", "alice")?;
    assert_eq!(first["username"], second["username"]);
    assert_eq!(first["profile"], second["profile"]);
    assert_ne!(first["token"], second["token"]);
    assert_eq!(remote(&first)?.check()?, remote(&second)?.check()?);
    execute(json!({"op":"logout","url":server.url,"token":first["token"]}))?;
    assert!(remote(&first)?.check().is_err());
    remote(&second)?.check()?;
    let db = rusqlite::Connection::open(dir.path().join("accounts.db"))?;
    let hash: String = db.query_row("SELECT password_hash FROM accounts", [], |row| row.get(0))?;
    assert!(hash.starts_with("$argon2id$"));
    let token_hash: String =
        db.query_row("SELECT token_hash FROM sessions", [], |row| row.get(0))?;
    assert_ne!(token_hash, second["token"]);
    db.execute("UPDATE sessions SET expires=0", [])?;
    assert!(remote(&second)?.check().is_err());
    Ok(())
}

#[test]
fn users_files_offline_workspace_and_snapshots_stay_separate() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("server");
    let profiles = root.path().join("profiles");
    let (server, first) = common::provision(&dir)?;
    let offline = root.path().join("offline");
    let mut guest = Store::open(&offline)?;
    guest.edit(
        Task,
        None,
        serde_json::from_value(json!({"title":"offline"}))?,
    )?;
    let alice = server.sign_in(&profiles, "login", "OWNER")?;
    let bob = server.sign_in(&profiles, "register", "Bob")?;
    assert_ne!(alice["profile"], bob["profile"]);
    assert!(!profiles.join("dayplify.db").exists());
    let mut a = local(&profiles, &alice)?;
    let mut b = local(&profiles, &bob)?;
    let task = a.edit(
        Task,
        None,
        serde_json::from_value(json!({"title":"private"}))?,
    )?;
    let file = root.path().join("file.txt");
    std::fs::write(&file, b"alice-only")?;
    let hash = a.attach(task, &file)?;
    let ra = remote(&alice)?;
    let rb = remote(&bob)?;
    assert!(ra.sync(&mut guest).is_err());
    assert!(rb.sync(&mut a).is_err());
    ra.sync(&mut a)?;
    rb.sync(&mut b)?;
    assert!(b.state()?.tasks.is_empty());
    assert!(rb.download(&b, &hash).is_err());
    assert!(b.blob(&hash).is_err());
    let http = Client::builder().no_proxy().build()?;
    let wrong = http
        .post(format!("{}/v1/sync", server.url))
        .bearer_auth(bob["token"].as_str().unwrap())
        .json(&a.next_exchange()?)
        .send()?;
    assert_eq!(wrong.status(), StatusCode::CONFLICT);
    let url = format!("{}/v1/files/{hash}", server.url);
    assert_eq!(http.get(&url).send()?.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        http.get(&url)
            .bearer_auth(bob["token"].as_str().unwrap())
            .send()?
            .status(),
        StatusCode::NOT_FOUND
    );
    let file = http
        .get(&url)
        .bearer_auth(first["token"].as_str().unwrap())
        .send()?;
    assert_eq!(file.headers()["cache-control"], "no-store");
    assert_eq!(file.bytes()?.as_ref(), b"alice-only");
    let other = b.edit(
        Task,
        None,
        serde_json::from_value(json!({"title":"other"}))?,
    )?;
    rb.sync(&mut b)?;
    ra.sync(&mut a)?;
    assert_eq!(a.state()?.tasks.len(), 1);
    assert_eq!(guest.state()?.tasks.len(), 1);
    assert_eq!(guest.snapshot()?["tasks"][0]["fields"]["title"], "offline");
    assert!(guest.get("server")?.is_none());
    drop(server);
    let saved = root.path().join("saved");
    let restored = root.path().join("restored");
    backup::create(&dir, &saved)?;
    backup::restore(&saved, &restored)?;
    let server = common::TestServer::start(&restored)?;
    for (name, expected, has_blob) in [("Owner", task, true), ("Bob", other, false)] {
        let fresh = root.path().join("fresh");
        let login = server.sign_in(&fresh, "login", name)?;
        let mut local = local(&fresh, &login)?;
        let client = remote(&login)?;
        client.sync(&mut local)?;
        assert_eq!(local.state()?.tasks.len(), 1);
        assert!(local.state()?.tasks.contains_key(&expected));
        assert_eq!(client.download(&local, &hash).is_ok(), has_blob);
    }
    Ok(())
}
