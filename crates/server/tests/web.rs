mod common;

use anyhow::Result;
use common::TestServer;
use dayplify_core::{model::Entity::Task, store::Store, sync::Remote};
use dayplify_server::{app_with_admin, initialize, registration};
use reqwest::{StatusCode as Code, blocking::Client};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn token(http: &Client, server: &TestServer, path: &str, username: &str) -> Result<String> {
    let session: Value = http
        .post(format!("{}/v1/{path}", server.url))
        // A client-supplied platform must never grant a task session.
        .header("x-dayplify-platform", "web_tasks")
        .json(&json!({"username":username,"password":"temporary-test-password"}))
        .send()?
        .error_for_status()?
        .json()?;
    assert_eq!(session["username"], username);
    Ok(session["token"].as_str().unwrap().into())
}

#[test]
fn creation_keys_are_scoped_to_the_account_and_exact_payload() -> Result<()> {
    let dir = tempdir()?;
    let (server, _) = common::provision(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    let owner = token(&http, &server, "tasks/login", "Owner")?;
    token(&http, &server, "register", "Other")?;
    let other = token(&http, &server, "tasks/login", "Other")?;
    let url = format!("{}/v1/tasks", server.url);
    let post = |session: &str, body: &Value| http.post(&url).bearer_auth(session).json(body).send();
    let create = |session: &str, body: &Value| -> Result<Uuid> {
        let reply: Value = post(session, body)?.error_for_status()?.json()?;
        Ok(serde_json::from_value(reply["id"].clone())?)
    };
    let request_id = Uuid::new_v4();
    let body = json!({"kind":"task","changes":{"title":"Invoice"},"request_id":request_id});
    let first = std::thread::scope(|scope| -> Result<Uuid> {
        let concurrent = scope.spawn(|| create(&owner, &body));
        let first = create(&owner, &body)?;
        assert_eq!(concurrent.join().unwrap()?, first);
        Ok(first)
    })?;
    assert_ne!(create(&other, &body)?, first);
    for (kind, title) in [("list", "Invoice"), ("task", "Receipt")] {
        let changed = json!({"kind":kind,"changes":{"title":title},"request_id":request_id});
        assert_eq!(post(&owner, &changed)?.status(), Code::CONFLICT);
    }
    let snapshot: Value = http
        .get(&url)
        .bearer_auth(&owner)
        .send()?
        .error_for_status()?
        .json()?;
    assert_eq!(snapshot["lists"], json!([]));
    assert_eq!(snapshot["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["tasks"][0]["id"], json!(first));
    let mut update = json!({"kind":"task","id":first,"changes":{"title":"Renamed"},
        "expected":snapshot["tasks"][0]["heads"],"request_id":request_id});
    assert_eq!(post(&owner, &update)?.status(), Code::UNPROCESSABLE_ENTITY);
    update.as_object_mut().unwrap().remove("request_id");
    post(&owner, &update)?.error_for_status()?;
    assert_eq!(create(&owner, &body)?, first);
    let snapshot: Value = http
        .get(&url)
        .bearer_auth(&owner)
        .send()?
        .error_for_status()?
        .json()?;
    assert_eq!(snapshot["tasks"][0]["fields"]["title"], "Renamed");

    // Intentionally creating a second identical item and legacy requests
    // without a key must both continue to work.
    let mut separate = body.clone();
    separate["request_id"] = json!(Uuid::new_v4());
    assert_ne!(create(&owner, &separate)?, first);
    separate.as_object_mut().unwrap().remove("request_id");
    assert_ne!(create(&owner, &separate)?, create(&owner, &separate)?);
    Ok(())
}

#[test]
fn web_sessions_are_short_lived_scoped_and_revocable() -> Result<()> {
    const ADMIN: &str = "admin-test-web-0000000000000000000000";
    let dir = tempdir()?;
    initialize(dir.path())?;
    registration(dir.path(), Some(true))?;
    let server = TestServer::start_router(app_with_admin(dir.path(), ADMIN)?)?;
    let http = Client::builder().no_proxy().build()?;
    let url = &server.url;
    let tasks = format!("{url}/v1/tasks");
    let native = token(&http, &server, "register", "Owner")?;
    registration(dir.path(), Some(false))?;
    let account = token(&http, &server, "me/login", "Owner")?;
    let web = token(&http, &server, "tasks/login", "Owner")?;
    assert_eq!(http.get(&tasks).send()?.status(), Code::UNAUTHORIZED);
    for other in [native.as_str(), &account, ADMIN] {
        for request in [http.get(&tasks), http.post(&tasks).json(&json!({}))] {
            assert_eq!(
                request.bearer_auth(other).send()?.status(),
                Code::UNAUTHORIZED
            );
        }
    }
    for request in [
        http.get(format!("{url}/v1/info")),
        http.get(format!("{url}/v1/files/invalid")),
        http.post(format!("{url}/v1/sync")).json(&json!({})),
        http.get(format!("{url}/v1/me")),
        http.post(format!("{url}/v1/me/sessions/revoke-others")),
        http.get(format!("{url}/admin/api/overview")),
    ] {
        assert_eq!(
            request.bearer_auth(&web).send()?.status(),
            Code::UNAUTHORIZED
        );
    }
    let me: Value = http
        .get(format!("{url}/v1/me"))
        .bearer_auth(&account)
        .send()?
        .error_for_status()?
        .json()?;
    let session = me["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["platform"] == "web_tasks")
        .unwrap();
    assert_eq!(
        session["expires"].as_i64().unwrap() - session["issued_at"].as_i64().unwrap(),
        1800
    );
    let read = || http.get(&tasks).bearer_auth(&web).send();
    assert_eq!(read()?.status(), Code::OK);
    http.post(format!(
        "{url}/v1/me/sessions/{}/revoke",
        session["id"].as_str().unwrap()
    ))
    .bearer_auth(&account)
    .send()?
    .error_for_status()?;
    assert_eq!(read()?.status(), Code::UNAUTHORIZED);
    assert_eq!(
        http.post(&tasks)
            .bearer_auth(&web)
            .json(&json!({"kind":"task","changes":{"title":"revoked"}}))
            .send()?
            .status(),
        Code::UNAUTHORIZED
    );
    let another = token(&http, &server, "tasks/login", "Owner")?;
    let logout = http
        .post(format!("{url}/v1/logout"))
        .bearer_auth(&another)
        .send()?;
    assert_eq!(logout.status(), Code::NO_CONTENT);
    assert_eq!(
        http.get(&tasks).bearer_auth(&another).send()?.status(),
        Code::UNAUTHORIZED
    );
    Remote::new(url, &native)?.check()?;
    Ok(())
}

#[test]
fn web_edits_sync_with_native_without_exposing_files_or_overwriting_stale_fields() -> Result<()> {
    let dir = tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    for path in ["", "/web.js", "/web.css", "/mark.svg"] {
        let response = http
            .get(format!("{}/web{path}", server.url))
            .send()?
            .error_for_status()?;
        if path.is_empty() {
            assert_eq!(response.url().path(), "/web/");
        }
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert!(
            response.headers()["content-security-policy"]
                .to_str()?
                .contains("frame-ancestors 'none'")
        );
        assert!(!response.bytes()?.is_empty());
    }
    let web = token(&http, &server, "tasks/login", "Owner")?;
    let tasks = format!("{}/v1/tasks", server.url);
    let read = |key: &str| -> Result<Value> {
        let response = http
            .get(&tasks)
            .bearer_auth(key)
            .send()?
            .error_for_status()?;
        assert_eq!(response.headers()["cache-control"], "no-store");
        Ok(response.json()?)
    };
    let write = |key: &str, body: Value| http.post(&tasks).bearer_auth(key).json(&body).send();
    let create = |kind: &str, changes: Value| -> Result<Uuid> {
        let reply: Value = write(&web, json!({"kind":kind,"changes":changes}))?
            .error_for_status()?
            .json()?;
        Ok(serde_json::from_value(reply["id"].clone())?)
    };
    let list = create("list", json!({"title":"📚 出差"}))?;
    let task = create(
        "task",
        json!({"title":"报销","list":list,"notes":"收据","due":"2028-02-29"}),
    )?;
    let before = read(&web)?;
    assert_eq!(before["lists"][0]["id"], json!(list));
    assert_eq!(
        before["lists"][0]["list_icon"],
        json!({"emoji":"📚","label":"出差"})
    );
    let heads = &before["tasks"][0]["heads"];
    let update =
        |changes: Value| json!({"kind":"task","id":task,"changes":changes,"expected":heads});

    token(&http, &server, "register", "Other")?;
    let other_web = token(&http, &server, "tasks/login", "Other")?;
    assert_eq!(read(&other_web)?["tasks"], json!([]));
    assert_eq!(
        write(&other_web, update(json!({"done":true})))?.status(),
        Code::CONFLICT
    );

    let home = tempdir()?;
    let mut local = Store::open(home.path())?;
    let remote = Remote::new(&server.url, owner["token"].as_str().unwrap())?;
    remote.connect(&mut local, false)?;
    remote.sync(&mut local)?;
    assert_eq!(local.state()?.tasks[&task].fields["list"], json!(list));
    local.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"title":"报销机票"}))?,
    )?;
    let file = home.path().join("receipt.txt");
    std::fs::write(&file, b"invoice")?;
    local.attach(task, &file)?;
    remote.sync(&mut local)?;

    // A stale editor can still change an independent field. A conflicting
    // multi-field edit must fail as a whole.
    write(&web, update(json!({"done":true})))?.error_for_status()?;
    assert_eq!(
        write(&web, update(json!({"title":"旧表单","notes":"覆盖"})))?.status(),
        Code::CONFLICT
    );
    let after = read(&web)?;
    let row = &after["tasks"][0];
    assert_eq!(row["fields"]["title"], "报销机票");
    assert_eq!(row["fields"]["notes"], "收据");
    assert!(row.get("conflicts").is_none_or(|items| items == &json!([])));
    assert!(!row.to_string().contains("file:"));
    assert!(!row.to_string().contains("receipt.txt"));
    let store = Store::open(
        dir.path()
            .join("users")
            .join(owner["account_id"].as_str().unwrap()),
    )?;
    assert_eq!(store.snapshot()?["pending"], 0);

    for changes in [
        json!({"graph":{"source":{}}}),
        json!({(format!("file:{}", Uuid::new_v4())):null}),
        json!({"due":"2028-02-30"}),
        json!({"title":" "}),
    ] {
        let mut invalid = update(changes);
        invalid["expected"] = row["heads"].clone();
        assert_eq!(write(&web, invalid)?.status(), Code::UNPROCESSABLE_ENTITY);
    }
    let missing = json!({"kind":"task","id":task,"changes":{"notes":"lost"}});
    assert_eq!(write(&web, missing)?.status(), Code::UNPROCESSABLE_ENTITY);

    write(&web, update(json!({"deleted":true})))?.error_for_status()?;
    let deleted = read(&web)?;
    assert!(deleted["tasks"][0]["deleted_at"].is_number());
    let mut restore = update(json!({"deleted":false}));
    restore["expected"] = deleted["tasks"][0]["heads"].clone();
    write(&web, restore)?.error_for_status()?;
    remote.sync(&mut local)?;
    let state = local.state()?;
    let synced = &state.tasks[&task];
    assert_eq!(synced.fields["done"], true);
    assert_eq!(synced.fields["deleted"], false);
    assert!(synced.fields.keys().any(|key| key.starts_with("file:")));
    Ok(())
}

#[test]
fn web_groups_sync_and_ungroup_without_hiding_lists_or_tasks() -> Result<()> {
    let dir = tempdir()?;
    let (server, owner) = common::provision(dir.path())?;
    let http = Client::builder().no_proxy().build()?;
    let web = token(&http, &server, "tasks/login", "Owner")?;
    let url = format!("{}/v1/tasks", server.url);
    let read = || -> Result<Value> {
        Ok(http
            .get(&url)
            .bearer_auth(&web)
            .send()?
            .error_for_status()?
            .json()?)
    };
    let post = |body: Value| http.post(&url).bearer_auth(&web).json(&body).send();
    let create = |kind: &str, changes: Value| -> Result<Uuid> {
        let reply: Value = post(json!({"kind":kind,"changes":changes}))?
            .error_for_status()?
            .json()?;
        Ok(serde_json::from_value(reply["id"].clone())?)
    };
    let group = create("group", json!({"title":"工作"}))?;
    let list = create("list", json!({"title":"出差","group":group}))?;
    let task = create("task", json!({"title":"报销","list":list}))?;
    let before = read()?;
    assert_eq!(before["groups"][0]["id"], json!(group));
    assert_eq!(before["lists"][0]["fields"]["group"], json!(group));
    let change_group = |changes: Value| {
        json!({
            "kind":"group","id":group,"changes":changes,"expected":before["groups"][0]["heads"]
        })
    };
    post(change_group(json!({"title":"公司"})))?.error_for_status()?;
    assert_eq!(
        post(change_group(json!({"title":"旧名"})))?.status(),
        Code::CONFLICT
    );
    assert_eq!(
        post(change_group(json!({"group":group})))?.status(),
        Code::UNPROCESSABLE_ENTITY
    );

    let home = tempdir()?;
    let mut local = Store::open(home.path())?;
    let remote = Remote::new(&server.url, owner["token"].as_str().unwrap())?;
    remote.connect(&mut local, false)?;
    remote.sync(&mut local)?;
    let state = local.state()?;
    assert_eq!(state.groups[&group].fields["title"], "公司");
    assert_eq!(state.lists[&list].fields["group"], json!(group));

    let move_list = |target: Value, snapshot: &Value| {
        json!({
            "kind":"list","id":list,"changes":{"group":target},"expected":snapshot["lists"][0]["heads"]
        })
    };
    post(move_list(Value::Null, &before))?.error_for_status()?;
    let moved = read()?;
    assert!(moved["lists"][0]["fields"]["group"].is_null());
    post(move_list(json!(group), &moved))?.error_for_status()?;
    post(change_group(json!({"deleted":true})))?.error_for_status()?;
    let after = read()?;
    assert_eq!(after["groups"], json!([]));
    assert_eq!(after["lists"][0]["id"], json!(list));
    assert!(after["lists"][0]["fields"]["group"].is_null());
    assert_eq!(after["tasks"][0]["id"], json!(task));
    assert_eq!(after["tasks"][0]["fields"]["list"], json!(list));
    assert_eq!(
        post(json!({"kind":"list","changes":{"title":"stale","group":group}}))?.status(),
        Code::CONFLICT
    );
    Ok(())
}
