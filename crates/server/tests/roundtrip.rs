mod common;
use anyhow::Result;
use dayplify_core::{
    model::{
        BATCH,
        Entity::{Group, List, Task},
        Fields,
    },
    store::Store,
    sync::Remote,
};
use dayplify_server::{app, initialize};
use serde_json::{Value, json};
use tempfile::tempdir;

fn fields(obj: Value) -> Fields {
    serde_json::from_value(obj).unwrap()
}

#[test]
fn group_edits_stay_pending_until_the_server_supports_them() -> Result<()> {
    use axum::{Json, Router, routing::get};
    let id = uuid::Uuid::new_v4();
    let legacy = common::TestServer::start_router(Router::new().route(
        "/v1/info",
        get(move || async move { Json(json!({"protocol":1, "instance":id, "generation":id})) }),
    ))?;
    let home = tempdir()?;
    let mut client = Store::open(home.path())?;
    let remote = Remote::new(&legacy.url, "test")?;
    remote.connect(&mut client, false)?;
    let group = client.edit(Group, None, fields(json!({"title":"House"})))?;
    let before = client.next_exchange()?.push;
    assert!(
        remote
            .sync(&mut client)
            .unwrap_err()
            .to_string()
            .contains("更新同步服务器")
    );
    assert_eq!(client.next_exchange()?.push, before);
    assert_eq!(client.state()?.groups[&group].fields["title"], "House");
    Ok(())
}

#[test]
fn a_server_advertising_receipts_must_acknowledge_pushes_after_the_first_page() -> Result<()> {
    use axum::{
        Json, Router,
        routing::{get, post},
    };
    use dayplify_core::model::Exchange;
    let id = uuid::Uuid::new_v4();
    let server = common::TestServer::start_router(
        Router::new()
            .route(
                "/v1/info",
                get(move || async move {
                    Json(
                        json!({"protocol":1, "instance":id, "generation":id, "sync_receipts":true}),
                    )
                }),
            )
            .route(
                "/v1/sync",
                post(move |Json(exchange): Json<Exchange>| async move {
                    // The read half returned a valid empty page but dropped the push.
                    Json(
                        json!({"instance":id, "generation":id, "cursor":exchange.after,
                "events":[], "more":false}),
                    )
                }),
            ),
    )?;
    let root = tempdir()?;
    let mut client = Store::open(root.path())?;
    let remote = Remote::new(&server.url, "test")?;
    remote.connect(&mut client, false)?;
    dayplify_core::store::put_setting(&client.db, "cursor", "19")?;
    client.edit(Task, None, fields(json!({"title":"Must stay pending"})))?;
    let before = client.next_exchange()?;
    assert!(remote.sync(&mut client).is_err());
    assert_eq!(client.next_exchange()?.after, before.after);
    assert_eq!(client.next_exchange()?.push, before.push);
    Ok(())
}

#[test]
fn concurrent_ungroup_and_offline_move_keep_the_list_visible() -> Result<()> {
    let (a, b, server) = (tempdir()?, tempdir()?, tempdir()?);
    let mut left = Store::open(a.path())?;
    let mut right = Store::open(b.path())?;
    let mut hub = Store::open(server.path())?;
    left.bind("local", hub.identity()?, false)?;
    right.bind("local", hub.identity()?, false)?;
    let mut sync = |client: &mut Store| {
        let req = client.next_exchange()?;
        client.acknowledge(&req, hub.exchange(&req)?)
    };
    let group = left.edit(Group, None, fields(json!({"title":"Work"})))?;
    let list = left.edit(List, None, fields(json!({"title":"Invoices"})))?;
    sync(&mut left)?;
    sync(&mut right)?;
    assert_eq!(right.snapshot()?["groups"][0]["fields"]["title"], "Work");
    left.edit(Group, Some(group), fields(json!({"deleted":true})))?;
    right.edit(List, Some(list), fields(json!({"group":group})))?;
    let task = right.edit(Task, None, fields(json!({"title":"Send","list":list})))?;
    sync(&mut left)?;
    sync(&mut right)?;
    sync(&mut left)?;
    for store in [&left, &right, &hub] {
        let state = store.state()?;
        assert!(state.groups[&group].deleted_at.is_some());
        assert!(state.lists[&list].fields["group"].is_null());
        assert_eq!(state.tasks[&task].fields["list"], json!(list));
    }
    Ok(())
}

#[test]
fn survives_restart_and_lost_ack_then_converges() -> Result<()> {
    let a = tempdir()?;
    let b = tempdir()?;
    let server = tempdir()?;
    let mut left = Store::open(a.path())?;
    let mut right = Store::open(b.path())?;
    let mut hub = Store::open(server.path())?;
    let id = left.edit(
        Task,
        None,
        fields(json!({"title":"报销 😀","notes":"one\ntwo\nthree\n","due":"2028-01-15"})),
    )?;
    let invoice = a.path().join("发票.txt");
    std::fs::write(&invoice, b"invoice")?;
    let hash = left.attach(id, &invoice)?;
    drop(left);
    let mut left = Store::open(a.path())?;
    assert_eq!(left.state()?.tasks[&id].fields["title"], "报销 😀");
    assert!(left.bind("local", hub.identity()?, false).is_err());
    left.bind("local", hub.identity()?, true)?;
    right.bind("local", hub.identity()?, true)?;
    let first = left.next_exchange()?;
    hub.save_blob(&hash, &left.blob(&hash)?)?;
    let _lost = hub.exchange(&first)?;
    let retry = left.next_exchange()?;
    hub.save_blob(&hash, &left.blob(&hash)?)?;
    assert_eq!(first.push, retry.push);
    let reply = hub.exchange(&retry)?;
    assert_eq!(reply.events.len(), 2);
    assert_eq!(hub.state()?.tasks.len(), 1);
    assert_eq!(
        hub.state()?.tasks[&id]
            .fields
            .keys()
            .filter(|k| k.starts_with("file:"))
            .count(),
        1
    );
    assert_eq!(std::fs::read_dir(server.path().join("files"))?.count(), 1);
    left.acknowledge(&retry, reply)?;
    fn round(client: &mut Store, server: &mut Store) -> Result<()> {
        let req = client.next_exchange()?;
        let page = server.exchange(&req)?;
        client.acknowledge(&req, page)
    }
    round(&mut right, &mut hub)?;
    left.edit(
        Task,
        Some(id),
        fields(json!({"notes":"ONE\ntwo\nthree\n","star":true})),
    )?;
    right.edit(
        Task,
        Some(id),
        fields(json!({"notes":"one\ntwo\nTHREE\n","done":true})),
    )?;
    round(&mut right, &mut hub)?;
    round(&mut left, &mut hub)?;
    round(&mut right, &mut hub)?;
    let state = left.state()?;
    let task = &state.tasks[&id];
    assert_eq!(task.fields["notes"], "ONE\ntwo\nTHREE\n");
    assert_eq!(task.fields["done"], true);
    assert_eq!(task.fields["star"], true);
    assert_eq!(right.state()?.tasks[&id].fields, task.fields);
    left.edit(Task, Some(id), fields(json!({"deleted":true})))?;
    right.edit(Task, Some(id), fields(json!({"title":"离线改动"})))?;
    round(&mut left, &mut hub)?;
    round(&mut right, &mut hub)?;
    round(&mut left, &mut hub)?;
    let deleted = left.state()?;
    assert_eq!(deleted.tasks[&id].fields["title"], "离线改动");
    assert!(deleted.tasks[&id].deleted_at.is_some());
    left.edit(Task, Some(id), fields(json!({"deleted":false})))?;
    assert!(left.state()?.tasks[&id].deleted_at.is_none());
    assert!(left.bind("different", hub.identity()?, true).is_err());
    Ok(())
}

#[test]
fn stale_form_can_save_independent_fields_but_cannot_silently_clobber_a_new_value() -> Result<()> {
    let home = tempdir()?;
    let mut local = Store::open(home.path())?;
    let id = local.edit(
        Task,
        None,
        fields(json!({"title":"原始标题","notes":"待确认"})),
    )?;
    let heads = local.state()?.tasks[&id].heads.clone();
    let mut background = Store::open(home.path())?;
    background.edit(Task, Some(id), fields(json!({"title":"已更新"})))?;
    local.edit_observed(
        Task,
        Some(id),
        fields(json!({"notes":"已核对"})),
        Some(heads.clone()),
    )?;
    assert!(
        local
            .edit_observed(
                Task,
                Some(id),
                fields(json!({"title":"旧表单","due":"2028-01-02"})),
                Some(heads)
            )
            .is_err()
    );
    let snapshot = local.snapshot()?;
    assert_eq!(
        snapshot["tasks"][0]["fields"],
        json!({"title":"已更新","notes":"已核对"})
    );
    assert_eq!(snapshot["pending"], 3);
    Ok(())
}

#[test]
fn batch_is_atomic_and_conflicts_recoverable() -> Result<()> {
    let a = tempdir()?;
    let h = tempdir()?;
    let mut client = Store::open(a.path())?;
    let mut server = Store::open(h.path())?;
    client.bind("local", server.identity()?, false)?;
    let id = client.edit(Task, None, fields(json!({"title":"First"})))?;
    client.edit(Task, Some(id), fields(json!({"title":"Second"})))?;
    let mut req = client.next_exchange()?;
    req.push[1].changes.insert("title".into(), json!(" "));
    assert!(server.exchange(&req).is_err());
    assert!(server.state()?.tasks.is_empty());
    let mut req = client.next_exchange()?;
    req.push[1].parents.clear();
    req.push.reverse();
    server.exchange(&req)?;
    let result = server.state()?;
    assert_eq!(result.tasks[&id].fields["title"], "Second");
    assert_eq!(result.tasks[&id].conflicts[0]["value"], "First");
    Ok(())
}

#[test]
fn a_bad_size_on_one_copy_of_a_file_does_not_block_other_devices() -> Result<()> {
    let dir = tempdir()?;
    let (server, session) = common::provision(&dir.path().join("server"))?;
    let remote = Remote::new(&server.url, session["token"].as_str().unwrap())?;
    let mut local = Store::open(dir.path().join("local"))?;
    let mut peer = Store::open(dir.path().join("peer"))?;
    remote.connect(&mut local, false)?;
    remote.connect(&mut peer, false)?;
    let task = local.edit(Task, None, fields(json!({"title":"Receipt"})))?;
    let file = dir.path().join("receipt.txt");
    std::fs::write(&file, b"paid")?;
    let hash = local.attach(task, &file)?;
    // A second, damaged reference can share the hash of a valid upload.
    let bad_key = format!("file:{}", uuid::Uuid::new_v4());
    local.edit(
        Task,
        Some(task),
        fields(json!({
            (bad_key.clone()):{"hash":hash,"name":"copy.txt","size":7}
        })),
    )?;
    local.edit(Task, Some(task), fields(json!({"star":true})))?;
    let other = peer.edit(Task, None, fields(json!({"title":"Meeting"})))?;
    remote.sync(&mut peer)?;
    assert_eq!(remote.sync(&mut local)?["waiting"], 1);
    assert_eq!(local.snapshot()?["pending"], 1);
    assert!(local.state()?.tasks.contains_key(&other));
    remote.sync(&mut peer)?;
    let state = peer.state()?;
    assert_eq!(state.tasks[&task].fields["star"], true);
    assert!(!state.tasks[&task].fields.contains_key(&bad_key));
    remote.download(&peer, &hash)?;
    assert_eq!(peer.blob(&hash)?, b"paid");
    assert_eq!(remote.sync(&mut local)?["sent"], 0);
    Ok(())
}

#[test]
fn two_clients_over_http_files_auth_pagination_and_mode_reopen() -> Result<()> {
    let home = tempdir()?;
    let a = tempdir()?;
    let b = tempdir()?;
    assert!(app(home.path()).is_err());
    let (running, session) = common::provision(home.path())?;
    let key = session["token"].as_str().unwrap();
    assert!(initialize(home.path()).is_err());
    assert!(app(home.path()).is_err());
    let url = running.url.clone();
    let remote = Remote::new(&url, key)?;
    let info: Value = reqwest::blocking::Client::builder()
        .no_proxy()
        .build()?
        .get(format!("{url}/v1/info"))
        .bearer_auth(key)
        .send()?
        .error_for_status()?
        .json()?;
    assert_eq!(info["sync_receipts"], true);
    assert!(Remote::new("http://example.org", key).is_err());
    assert!(Remote::new(&url, "invalid")?.check().is_err());
    let mut left = Store::open(a.path())?;
    let mut right = Store::open(b.path())?;
    let group = left.edit(Group, None, fields(json!({"title":"工作"})))?;
    let list = left.edit(List, None, fields(json!({"title":"出差","group":group})))?;
    let task = left.edit(Task, None, fields(json!({"title":"发票","list":list})))?;
    let file = a.path().join("报销.txt");
    std::fs::write(&file, b"offline invoice")?;
    let hash = left.attach(task, &file)?;
    std::fs::remove_file(&file)?;
    assert_eq!(left.blob(&hash)?, b"offline invoice");
    for i in 0..(BATCH + 1) {
        left.edit(Task, None, fields(json!({"title":format!("Task {i}")})))?;
    }
    remote.connect(&mut left, true)?;
    remote.connect(&mut right, false)?;
    remote.sync(&mut left)?;
    remote.sync(&mut right)?;
    assert_eq!(right.state()?.tasks.len(), BATCH + 2);
    assert_eq!(right.state()?.groups[&group].fields["title"], "工作");
    assert_eq!(right.state()?.lists[&list].fields["group"], json!(group));
    assert_eq!(right.state()?.lists[&list].fields["title"], "出差");
    assert!(right.blob(&hash).is_err());
    remote.download(&right, &hash)?;
    assert_eq!(right.blob(&hash)?, b"offline invoice");
    assert!(right.save_blob(&hash, b"corrupt").is_err());
    assert!(right.blob("../dayplify.db").is_err());
    assert_eq!(remote.sync(&mut left)?["sent"], 0);
    drop(remote);
    drop(running);
    let _reopened = app(home.path())?;
    let user = home
        .path()
        .join("users")
        .join(session["account_id"].as_str().unwrap());
    assert_eq!(Store::open(user)?.state()?.tasks.len(), BATCH + 2);
    Ok(())
}
