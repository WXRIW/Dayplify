mod common;
use anyhow::Result;
use dayplify_core::{model::Entity::Task, store::Store, sync::Remote};
use dayplify_server::{app, backup, registration};
use serde_json::json;
use tempfile::tempdir;

fn add(client: &mut Store, title: &str) -> Result<uuid::Uuid> {
    client.edit(Task, None, serde_json::from_value(json!({"title":title}))?)
}
fn send(client: &mut Store, server: &mut Store) -> Result<()> {
    let req = client.next_exchange()?;
    for hash in req.push.iter().flat_map(|op| op.files()) {
        server.save_blob(hash, &client.blob(hash)?)?;
    }
    let page = server.exchange(&req)?;
    client.acknowledge(&req, page)
}

#[test]
fn snapshots_cannot_be_modified_as_live_servers() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let backup = root.path().join("snapshot");
    let output = root.path().join("restored");
    dayplify_server::initialize(&dir)?;
    backup::create(&dir, &backup)?;
    assert!(app(&backup).is_err());
    assert!(registration(&backup, Some(true)).is_err());
    assert!(!backup.join("server.lock").exists());
    backup::restore(&backup, &output)?;
    assert!(!registration(&output, None)?);
    let _router = app(&output)?;
    Ok(())
}

#[test]
fn backups_refuse_an_account_format_the_server_cannot_open() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    dayplify_server::initialize(&dir)?;
    rusqlite::Connection::open(dir.join("accounts.db"))?
        .execute_batch("PRAGMA user_version=999")?;
    assert!(app(&dir).is_err());
    assert!(backup::create(&dir, &snapshot).is_err());
    assert!(!snapshot.exists());
    Ok(())
}

#[test]
fn backups_reject_inconsistent_account_schemas_before_publishing() -> Result<()> {
    for damage in [
        // A database rebuilt from SQL can lose its version marker while
        // retaining all the columns that migration would try to add.
        "PRAGMA user_version=0",
        "DROP TABLE security_events",
        "ALTER TABLE sessions DROP COLUMN portal",
    ] {
        let root = tempdir()?;
        let live = root.path().join("live");
        let backup = root.path().join("snapshot");
        dayplify_server::initialize(&live)?;
        rusqlite::Connection::open(live.join("accounts.db"))?.execute_batch(damage)?;
        assert!(backup::create(&live, &backup).is_err(), "{damage}");
        assert!(!backup.exists());
        assert!(app(&live).is_err(), "{damage}");
    }
    Ok(())
}

#[test]
fn backups_reject_workspaces_missing_the_sync_state() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = live
        .join("users")
        .join(account["account_id"].as_str().unwrap());
    let mut hub = Store::open(&user)?;
    add(&mut hub, "Invoice")?;
    hub.db
        .execute_batch("DROP INDEX outbox; ALTER TABLE events DROP COLUMN synced")?;
    drop(hub);
    assert!(Store::open(&user).is_err());
    assert!(backup::create(&live, &snapshot).is_err());
    assert!(!snapshot.exists());
    Ok(())
}

#[test]
fn backups_reject_events_unreachable_from_the_initial_cursor() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = live
        .join("users")
        .join(account["account_id"].as_str().unwrap());
    let mut hub = Store::open(&user)?;
    add(&mut hub, "Invoice")?;
    // A zero-based rebuild passes SQLite integrity_check, but the very first
    // sync starts after zero, so this task never reaches a new device.
    hub.db.execute("UPDATE events SET seq=0", [])?;
    assert_eq!(hub.state()?.tasks.len(), 1);
    let mut device = Store::open(root.path().join("device"))?;
    device.bind("local", hub.identity()?, false)?;
    send(&mut device, &mut hub)?;
    assert!(device.state()?.tasks.is_empty());
    drop(hub);
    assert!(backup::create(&live, &snapshot).is_err());
    assert!(!snapshot.exists());

    // A gap is legitimate after retried writes. A fresh peer must receive
    // the event from a restored copy even if its sequence starts above one.
    let mut hub = Store::open(&user)?;
    hub.db.execute("UPDATE events SET seq=7", [])?;
    add(&mut hub, "Receipt")?;
    drop(hub);
    backup::create(&live, &snapshot)?;
    let restored = root.path().join("restored");
    backup::restore(&snapshot, &restored)?;
    let mut recovered = Store::open(restored.join(user.strip_prefix(&live)?))?;
    device.reconcile(recovered.generation()?)?;
    send(&mut device, &mut recovered)?;
    assert_eq!(device.state()?.tasks.len(), 2);
    Ok(())
}

#[test]
fn backups_reject_event_tables_that_cannot_accept_a_sync_write() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = live
        .join("users")
        .join(account["account_id"].as_str().unwrap());
    let mut hub = Store::open(&user)?;
    add(&mut hub, "Invoice")?;
    // A table rebuilt from a SELECT can have all the right event columns
    // and values but lose the unique ID required by insert-on-retry.
    hub.db.execute_batch(
        "ALTER TABLE events RENAME TO original;
         CREATE TABLE events AS SELECT * FROM original;
         DROP TABLE original;",
    )?;
    drop(hub);
    let mut hub = Store::open(&user)?;
    assert_eq!(hub.state()?.tasks.len(), 1);
    assert!(add(&mut hub, "New task").is_err());
    drop(hub);
    assert!(backup::create(&live, &snapshot).is_err());
    assert!(!snapshot.exists());
    Ok(())
}

#[test]
fn a_rebuilt_event_log_must_assign_cursors_to_new_edits() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = live
        .join("users")
        .join(account["account_id"].as_str().unwrap());
    let mut hub = Store::open(&user)?;
    add(&mut hub, "Before")?;
    hub.db.execute_batch(
        "ALTER TABLE events RENAME TO original;
         CREATE TABLE events(seq INTEGER, id TEXT UNIQUE, item TEXT, ms INTEGER, body TEXT, synced INTEGER);
         INSERT INTO events SELECT * FROM original;
         DROP TABLE original;",
    )?;
    // The existing sequence is valid. A new insert would receive NULL.
    assert_eq!(hub.state()?.tasks.len(), 1);
    drop(hub);
    assert!(backup::create(&live, &snapshot).is_err());
    assert!(!snapshot.exists());
    Ok(())
}

#[test]
fn backup_requires_generation_writes_to_replace_the_previous_value() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = live
        .join("users")
        .join(account["account_id"].as_str().unwrap());
    let hub = Store::open(&user)?;
    let before = uuid::Uuid::new_v4();
    dayplify_core::store::put_setting(&hub.db, "generation", &before.to_string())?;
    hub.db.execute_batch(
        "ALTER TABLE meta RENAME TO original;
         CREATE TABLE meta AS SELECT * FROM original;
         DROP TABLE original;",
    )?;
    drop(hub);
    assert!(backup::create(&live, &snapshot).is_err());
    assert!(!snapshot.exists());
    assert_eq!(Store::open(&user)?.generation()?, before);
    Ok(())
}

#[test]
fn checking_a_legacy_snapshot_does_not_upgrade_it_in_place() -> Result<()> {
    let root = tempdir()?;
    let live = root.path().join("live");
    let backup = root.path().join("snapshot");
    let restored = root.path().join("restored");
    dayplify_server::initialize(&live)?;
    rusqlite::Connection::open(live.join("accounts.db"))?.execute_batch(
        "DROP TABLE security_events; DROP INDEX account_status;
         ALTER TABLE sessions DROP COLUMN last_active; ALTER TABLE sessions DROP COLUMN portal;
         PRAGMA user_version=1;",
    )?;
    let version = |dir: &std::path::Path| {
        rusqlite::Connection::open(dir.join("accounts.db"))?.pragma_query_value(
            None,
            "user_version",
            |row| row.get::<_, i64>(0),
        )
    };
    backup::create(&live, &backup)?;
    backup::restore(&backup, &restored)?;
    assert_eq!(version(&restored)?, 1);
    drop(app(&restored)?);
    assert_eq!(version(&restored)?, 2);
    assert_eq!(version(&live)?, 1);
    assert_eq!(version(&backup)?, 1);
    Ok(())
}

#[test]
fn a_read_only_snapshot_restores_to_a_writable_server() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let restored = root.path().join("restored");
    let (running, owner) = common::provision(&dir)?;
    drop(running);
    let user = std::path::Path::new("users").join(owner["account_id"].as_str().unwrap());
    let mut hub = Store::open(dir.join(&user))?;
    let task = add(&mut hub, "Invoice")?;
    let file = root.path().join("receipt");
    std::fs::write(&file, b"receipt")?;
    let hash = hub.attach(task, &file)?;
    drop(hub);
    backup::create(&dir, &snapshot)?;

    let mut original = Vec::new();
    for file in [
        std::path::PathBuf::from("accounts.db"),
        user.join("dayplify.db"),
        user.join("files").join(&hash),
    ] {
        let path = snapshot.join(&file);
        let mut mode = path.metadata()?.permissions();
        original.push((file, mode.clone()));
        mode.set_readonly(true);
        std::fs::set_permissions(path, mode)?;
    }
    let result = backup::restore(&snapshot, &restored);
    for (file, mode) in &original {
        assert!(snapshot.join(file).metadata()?.permissions().readonly());
        std::fs::set_permissions(snapshot.join(file), mode.clone())?;
    }
    result?;
    for (file, _) in original {
        assert!(!restored.join(file).metadata()?.permissions().readonly());
    }
    assert!(registration(&restored, Some(true))?);
    let mut user = Store::open(restored.join(user))?;
    assert_eq!(user.blob(&hash)?, b"receipt");
    add(&mut user, "After restore")?;
    Ok(())
}

#[test]
fn backups_check_every_declared_size_even_when_a_blob_is_reused() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, owner) = common::provision(&dir)?;
    drop(running);
    let user = std::path::Path::new("users").join(owner["account_id"].as_str().unwrap());
    let mut hub = Store::open(dir.join(user))?;
    let task = add(&mut hub, "Invoice")?;
    let file = root.path().join("receipt");
    std::fs::write(&file, b"receipt")?;
    let hash = hub.attach(task, &file)?;
    // Earlier servers accepted references without comparing the byte count.
    hub.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({
            (format!("file:{}", uuid::Uuid::new_v4())): {
                "hash":hash, "size":1, "name":"copy"
            }
        }))?,
    )?;
    drop(hub);
    assert!(backup::create(&dir, &snapshot).is_err());
    assert!(!snapshot.exists());
    Ok(())
}

#[test]
fn corrupt_event_indexes_are_not_published_as_verified_backups() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("live");
    let backup = root.path().join("snapshot");
    let (running, owner) = common::provision(&dir)?;
    drop(running);
    let mut user = Store::open(
        dir.join("users")
            .join(owner["account_id"].as_str().unwrap()),
    )?;
    add(&mut user, "Invoice")?;
    user.db.execute(
        "UPDATE events SET item=?1",
        [uuid::Uuid::new_v4().to_string()],
    )?;
    drop(user);
    assert!(backup::create(&dir, &backup).is_err());
    assert!(!backup.exists());
    Ok(())
}

#[test]
fn cache_loss_does_not_block_unrelated_uploads_or_downloads() -> Result<()> {
    let root = tempdir()?;
    let (running, session) = common::provision(&root.path().join("server"))?;
    let remote = Remote::new(&running.url, session["token"].as_str().unwrap())?;
    let profile = root.path().join("owner");
    let mut owner = Store::open(&profile)?;
    let mut peer = Store::open(root.path().join("peer"))?;
    remote.connect(&mut owner, false)?;
    remote.connect(&mut peer, false)?;
    let incoming = add(&mut peer, "From peer")?;
    remote.sync(&mut peer)?;
    let task = add(&mut owner, "Invoice")?;
    let file = root.path().join("invoice.txt");
    std::fs::write(&file, b"lost")?;
    let lost = owner.attach(task, &file)?;
    std::fs::write(&file, b"original")?;
    let damaged = owner.attach(task, &file)?;
    std::fs::remove_file(profile.join("files").join(&lost))?;
    std::fs::write(profile.join("files").join(&damaged), b"modified")?;
    owner.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"star":true}))?,
    )?;
    let other = add(&mut owner, "From owner")?;

    let result = remote.sync(&mut owner)?;
    assert_eq!(result["waiting"], 2);
    assert_eq!(owner.snapshot()?["pending"], 2);
    assert!(owner.state()?.tasks.contains_key(&incoming));
    remote.sync(&mut peer)?;
    let state = peer.state()?;
    assert!(state.tasks.contains_key(&other));
    assert_eq!(state.tasks[&task].fields["star"], true);
    assert!(
        !state.tasks[&task]
            .fields
            .keys()
            .any(|k| k.starts_with("file:"))
    );
    drop(owner);
    let mut owner = Store::open(&profile)?;
    assert_eq!(remote.sync(&mut owner)?["sent"], 0);
    owner.save_blob(&lost, b"lost")?;
    assert_eq!(remote.sync(&mut owner)?["waiting"], 1);
    owner.save_blob(&damaged, b"original")?;
    assert_eq!(remote.sync(&mut owner)?["waiting"], 0);
    remote.sync(&mut peer)?;
    assert_eq!(owner.snapshot()?["tasks"], peer.snapshot()?["tasks"]);
    remote.download(&peer, &damaged)?;
    assert_eq!(peer.blob(&damaged)?, b"original");
    Ok(())
}

#[test]
fn damaged_cache_is_not_advertised_and_can_be_downloaded_again() -> Result<()> {
    let root = tempdir()?;
    let (running, session) = common::provision(&root.path().join("server"))?;
    let token = session["token"].as_str().unwrap();
    let remote = Remote::new(&running.url, token)?;
    let profile = root.path().join("owner");
    let mut owner = Store::open(&profile)?;
    remote.connect(&mut owner, false)?;
    let task = add(&mut owner, "Invoice")?;
    let file = root.path().join("invoice.txt");
    std::fs::write(&file, b"original")?;
    let hash = owner.attach(task, &file)?;
    remote.sync(&mut owner)?;
    assert_eq!(owner.snapshot()?["cached"], json!([hash]));
    let cached = profile.join("files").join(&hash);
    std::fs::write(&cached, b"modified")?;
    // Same length, different contents. Force a distinct mtime even on coarse filesystems.
    std::fs::File::options()
        .write(true)
        .open(&cached)?
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(5))?;
    assert_eq!(owner.snapshot()?["cached"], json!([]));
    let output = root.path().join("export.txt");
    dayplify_core::bridge::execute(json!({
        "op":"export","root":profile,"path":output,"hash":hash,"url":running.url,"token":token
    }))?;
    assert_eq!(std::fs::read(output)?, b"original");
    assert_eq!(owner.snapshot()?["cached"], json!([hash]));
    Ok(())
}

#[test]
fn backup_recovery_waits_for_an_imported_task_before_publishing_its_edits() -> Result<()> {
    use dayplify_core::bridge::execute;
    let root = tempdir()?;
    let original = root.path().join("server");
    let backup = root.path().join("backup");
    let restored = root.path().join("restored");
    let (running, session) = common::provision(&original)?;
    drop(running);
    let user = std::path::Path::new("users").join(session["account_id"].as_str().unwrap());
    backup::create(&original, &backup)?;
    let mut hub = Store::open(original.join(&user))?;
    let profile = root.path().join("owner");
    let mut owner = Store::open(&profile)?;
    let mut peer = Store::open(root.path().join("peer"))?;
    owner.bind("local", hub.identity()?, false)?;
    peer.bind("local", hub.identity()?, false)?;
    let snapshot: serde_json::Value =
        serde_json::from_str(include_str!("../../../samples/graph-todo.json"))?;
    let preview = execute(json!({"op":"preview_graph","root":profile,"snapshot":snapshot}))?;
    execute(
        json!({"op":"confirm_graph","root":profile,"snapshot":snapshot,"proof":preview["proof"]}),
    )?;
    let import = owner.next_exchange()?;
    let creation = import
        .push
        .iter()
        .find(|event| event.files().next().is_some())
        .unwrap();
    let task = creation.item;
    send(&mut owner, &mut hub)?;
    send(&mut peer, &mut hub)?;
    drop(hub);
    peer.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"notes":"Offline edit"}))?,
    )?;
    let other = add(&mut peer, "Unaffected")?;

    backup::restore(&backup, &restored)?;
    let mut hub = Store::open(restored.join(&user))?;
    peer.reconcile(hub.generation()?)?;
    send(&mut peer, &mut hub)?;
    assert!(
        !hub.state()?.tasks.contains_key(&task),
        "A new device would see a task with no title or list"
    );
    peer.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"done":true}))?,
    )?;
    send(&mut peer, &mut hub)?;
    assert!(hub.state()?.tasks.contains_key(&other));
    assert!(!hub.state()?.tasks.contains_key(&task));
    assert_eq!(peer.waiting()?, 1);
    owner.reconcile(hub.generation()?)?;
    send(&mut owner, &mut hub)?;
    send(&mut owner, &mut hub)?;
    send(&mut peer, &mut hub)?;
    send(&mut peer, &mut hub)?;
    assert_eq!(peer.waiting()?, 0);
    assert_eq!(peer.snapshot()?["pending"], 0);
    assert_eq!(hub.snapshot()?["tasks"], peer.snapshot()?["tasks"]);
    let state = hub.state()?;
    assert_eq!(state.tasks[&task].fields["notes"], "Offline edit");
    assert_eq!(state.tasks[&task].fields["done"], true);
    Ok(())
}

#[test]
fn recovered_file_can_be_supplied_later_by_another_device() -> Result<()> {
    let root = tempdir()?;
    let original = root.path().join("original");
    let snapshot = root.path().join("snapshot");
    let restored = root.path().join("restored");
    let (running, account) = common::provision(&original)?;
    drop(running);
    let user = std::path::Path::new("users").join(account["account_id"].as_str().unwrap());
    backup::create(&original, &snapshot)?;
    let mut hub = Store::open(original.join(&user))?;
    let mut owner = Store::open(root.path().join("owner"))?;
    let mut peer = Store::open(root.path().join("peer"))?;
    owner.bind("local", hub.identity()?, false)?;
    peer.bind("local", hub.identity()?, false)?;
    let task = add(&mut owner, "Invoice")?;
    let file = root.path().join("invoice.txt");
    std::fs::write(&file, b"receipt")?;
    let hash = owner.attach(task, &file)?;
    send(&mut owner, &mut hub)?;
    send(&mut peer, &mut hub)?;
    drop(hub);
    drop(owner);

    backup::restore(&snapshot, &restored)?;
    let mut hub = Store::open(restored.join(&user))?;
    peer.reconcile(hub.generation()?)?;
    send(&mut peer, &mut hub)?;
    send(&mut peer, &mut hub)?;
    assert_eq!(peer.waiting()?, 1);
    assert!(hub.blob(&hash).is_err());

    // The original device stays offline. The peer obtains the same file
    // independently, e.g. by attaching it to another task.
    let other = add(&mut peer, "Reimbursement")?;
    assert_eq!(peer.attach(other, &file)?, hash);
    send(&mut peer, &mut hub)?;
    send(&mut peer, &mut hub)?;
    assert_eq!(peer.waiting()?, 0);
    assert_eq!(hub.blob(&hash)?, b"receipt");
    assert_eq!(
        serde_json::to_value(hub.state()?)?,
        serde_json::to_value(peer.state()?)?
    );
    Ok(())
}

#[test]
fn interrupted_multipage_recovery_restarts_across_another_restore() -> Result<()> {
    use dayplify_core::model::BATCH;
    let root = tempdir()?;
    let live = root.path().join("live");
    let snapshot = root.path().join("snapshot");
    let (running, account) = common::provision(&live)?;
    drop(running);
    let user = std::path::Path::new("users").join(account["account_id"].as_str().unwrap());
    let home = root.path().join("first");
    let mut first = Store::open(&home)?;
    let mut second = Store::open(root.path().join("second"))?;
    let mut hub = Store::open(live.join(&user))?;
    let id = hub.identity()?;
    first.bind("local", id, false)?;
    second.bind("local", id, false)?;
    let task = add(&mut first, "Initial")?;
    for index in 0..2 * BATCH {
        add(&mut first, &format!("Before {index}"))?;
    }
    for client in [&mut first, &mut second] {
        for _ in 0..3 {
            send(client, &mut hub)?;
        }
    }
    drop(hub);
    backup::create(&live, &snapshot)?;
    let mut hub = Store::open(live.join(&user))?;
    first.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"title":"After backup"}))?,
    )?;
    for index in 0..BATCH {
        add(&mut first, &format!("After {index}"))?;
    }
    send(&mut first, &mut hub)?;
    send(&mut first, &mut hub)?;
    second.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"done":true}))?,
    )?;
    let offline = add(&mut first, "Offline")?;
    drop(hub);

    // The first replacement accepts a push but its reply arrives after
    // another restore. Both requests started at exactly the same cursor.
    let restore = |name: &str| -> Result<Store> {
        let target = root.path().join(name);
        backup::restore(&snapshot, &target)?;
        Store::open(target.join(&user))
    };
    let mut previous = restore("previous")?;
    first.reconcile(previous.generation()?)?;
    let stale = first.next_exchange()?;
    let late = previous.exchange(&stale)?;
    assert!(late.more);
    let mut hub = restore("current")?;
    first.reconcile(hub.generation()?)?;
    assert!(first.acknowledge(&stale, late).is_err());
    assert_eq!(first.next_exchange()?.after, 0);
    assert_eq!(first.next_exchange()?.push[0].item, offline);
    send(&mut first, &mut hub)?;
    drop(first);
    let mut first = Store::open(&home)?;
    assert!(!first.reconcile(hub.generation()?)?);
    assert_eq!(first.next_exchange()?.after, BATCH as i64);
    second.reconcile(hub.generation()?)?;
    let mut fresh = Store::open(root.path().join("fresh"))?;
    fresh.bind("local", id, false)?;
    fresh.reconcile(hub.generation()?)?;
    for _ in 0..8 {
        for client in [&mut second, &mut first, &mut fresh] {
            send(client, &mut hub)?;
        }
    }
    let expected = hub.snapshot()?;
    assert_eq!(hub.state()?.tasks.len(), 3 * BATCH + 2);
    assert_eq!(hub.state()?.tasks[&task].fields["title"], "After backup");
    assert_eq!(hub.state()?.tasks[&task].fields["done"], true);
    assert!(hub.state()?.tasks.contains_key(&offline));
    for client in [&first, &second, &fresh] {
        let actual = client.snapshot()?;
        assert_eq!(actual["pending"], 0);
        assert_eq!(actual["tasks"], expected["tasks"]);
    }
    Ok(())
}

#[test]
fn restore_then_reconcile_confirmed_and_offline_changes_across_two_clients() -> Result<()> {
    let root = tempdir()?;
    let dir = root.path().join("原服务");
    let backup_path = root.path().join("备份");
    let restored = root.path().join("恢复");
    let (running, account) = common::provision(&dir)?;
    let user = std::path::Path::new("users").join(account["account_id"].as_str().unwrap());
    assert!(backup::create(&dir, &backup_path).is_err());
    drop(running);
    let runtime = tokio::runtime::Runtime::new()?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let url = format!("http://{}", listener.local_addr()?);
    let mut left = Store::open(root.path().join("left"))?;
    let mut right = Store::open(root.path().join("right"))?;
    let mut hub = Store::open(dir.join(&user))?;
    let identity = hub.identity()?;
    left.bind(&url, identity, true)?;
    right.bind(&url, identity, true)?;
    let original = add(&mut left, "备份中已完成的任务")?;
    left.edit(
        Task,
        Some(original),
        serde_json::from_value(json!({"done":true}))?,
    )?;
    let path = root.path().join("发票.txt");
    std::fs::write(&path, b"first")?;
    let first = left.attach(original, &path)?;
    send(&mut left, &mut hub)?;
    send(&mut right, &mut hub)?;
    drop(hub);
    backup::create(&dir, &backup_path)?;
    assert!(backup::create(&dir, &backup_path).is_err());
    let mut hub = Store::open(dir.join(&user))?;
    let recent = add(&mut left, "备份后已同步")?;
    std::fs::write(&path, b"second")?;
    let second = left.attach(recent, &path)?;
    send(&mut left, &mut hub)?;
    send(&mut right, &mut hub)?;
    assert!(right.blob(&second).is_err());
    let offline = add(&mut right, "离线新增")?;
    std::fs::write(&path, b"third")?;
    let third = right.attach(offline, &path)?;
    let outdated = right.next_exchange()?;
    drop(hub);
    backup::restore(&backup_path, &restored)?;
    assert!(backup::restore(&backup_path, &dir).is_err());
    let mut server = Store::open(restored.join(&user))?;
    assert_eq!(server.identity()?, identity);
    assert_ne!(server.generation()?, identity);
    assert_eq!(server.blob(&first)?, b"first");
    assert!(server.exchange(&outdated).is_err());
    drop(server);
    let router = app(&restored)?;
    let handle = runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
    assert!(!registration(&restored, None)?);
    assert!(
        Remote::new(&url, account["token"].as_str().unwrap())?
            .check()
            .is_err()
    );
    let login = dayplify_core::sync::authenticate(
        root.path(),
        &url,
        "owner",
        "temporary-test-password",
        false,
    )?;
    let remote = Remote::new(&url, login["token"].as_str().unwrap())?;
    // A new bearer for the same account must not make a queued request from
    // a previous generation valid, even before attachment reconciliation.
    let stale = reqwest::blocking::Client::builder()
        .no_proxy()
        .build()?
        .post(format!("{url}/v1/sync"))
        .bearer_auth(login["token"].as_str().unwrap())
        .json(&outdated)
        .send()?;
    assert_eq!(stale.status(), reqwest::StatusCode::CONFLICT);
    assert!(
        !Store::open(restored.join(&user))?
            .state()?
            .tasks
            .contains_key(&offline)
    );
    let first_sync = remote.sync(&mut right)?;
    assert_eq!(first_sync["restored"], true);
    assert_eq!(first_sync["waiting"], 1);
    assert_eq!(Store::open(restored.join(&user))?.blob(&third)?, b"third");
    assert_eq!(remote.sync(&mut left)?["waiting"], 0);
    assert_eq!(remote.sync(&mut right)?["waiting"], 0);
    assert_eq!(remote.sync(&mut right)?["sent"], 0);
    assert_eq!(remote.sync(&mut left)?["sent"], 0);
    remote.download(&right, &second)?;
    assert_eq!(right.blob(&second)?, b"second");
    assert_eq!(right.state()?.tasks.len(), 3);
    let server = Store::open(restored.join(&user))?;
    assert_eq!(
        std::fs::read_dir(restored.join(&user).join("files"))?.count(),
        3
    );
    assert_eq!(
        serde_json::to_value(left.state()?)?,
        serde_json::to_value(server.state()?)?
    );
    assert_eq!(
        serde_json::to_value(right.state()?)?,
        serde_json::to_value(server.state()?)?
    );
    handle.abort();
    let _ = runtime.block_on(handle);
    drop(runtime);
    std::fs::write(
        backup_path.join(&user).join("files").join(first),
        b"corrupted",
    )?;
    let bad = root.path().join("broken");
    assert!(backup::restore(&backup_path, &bad).is_err());
    assert!(!bad.exists());
    Ok(())
}
