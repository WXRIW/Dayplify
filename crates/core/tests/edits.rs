use anyhow::Result;
use dayplify_core::{
    model::{
        Entity::{Group, List, Task},
        Event, Fields, Page, Workspace,
    },
    store::Store,
};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn fields(value: Value) -> Fields {
    serde_json::from_value(value).unwrap()
}

#[test]
fn every_native_call_checks_the_open_database_before_reading_or_writing() -> Result<()> {
    use dayplify_core::{bridge::execute, store::digest};
    let dir = tempdir()?;
    let url = "https://sync.example.org";
    let id = Uuid::new_v4();
    let profile = digest(format!("{url}\n{id}").as_bytes());
    let path = dir.path().join(&profile);
    let read = json!({"root":path, "workspace":profile, "op":"snapshot"});
    let write = json!({"root":path, "workspace":profile, "op":"edit",
        "kind":"task", "changes":{"title":"Only in A"}});
    assert!(execute(read.clone()).is_err());
    assert!(execute(write.clone()).is_err());
    assert!(!path.exists());
    Store::open(&path)?.bind(url, id, false)?;
    execute(write.clone())?;
    assert_eq!(
        execute(read.clone())?["tasks"][0]["fields"]["title"],
        "Only in A"
    );

    // An account can still be selected when a directory is restored in place.
    std::fs::rename(&path, dir.path().join("saved"))?;
    let mut other = Store::open(&path)?;
    other.bind(url, Uuid::new_v4(), false)?;
    assert!(execute(read).is_err());
    assert!(execute(write).is_err());
    assert!(execute(json!({"op":"snapshot", "root":path, "workspace":"Offline"})).is_err());
    assert!(other.state()?.tasks.is_empty());
    let offline = dir.path().join("Offline");
    execute(json!({"op":"snapshot", "root":offline, "workspace":"Offline"}))?;
    assert!(execute(json!({"op":"snapshot", "root":offline, "workspace":profile})).is_err());
    Ok(())
}

#[test]
fn partial_profile_restore_cannot_recreate_history_under_an_old_cursor() -> Result<()> {
    use dayplify_core::{bridge::execute, store::digest};
    let dir = tempdir()?;
    let url = "https://sync.example.org";
    let id = Uuid::new_v4();
    let profile = digest(format!("{url}\n{id}").as_bytes());
    let root = dir.path();
    let read = json!({"op":"snapshot", "root":root, "workspace":profile});
    let database = root.join("dayplify.db");
    std::fs::write(&database, [])?;
    assert!(execute(read.clone()).is_err());
    assert_eq!(database.metadata()?.len(), 0);
    let mut store = Store::open(root)?;
    store.bind(url, id, false)?;
    store
        .db
        .execute_batch("UPDATE meta SET value='10' WHERE key='cursor'; DROP TABLE events;")?;
    assert!(execute(read).is_err());
    assert!(Store::open(root).is_err());
    assert!(store.db.prepare("SELECT seq FROM events").is_err());
    Ok(())
}

#[test]
fn native_binding_error_has_a_stable_code_in_both_languages() -> Result<()> {
    use dayplify_core::bridge::{dayplify_call, dayplify_free};
    use std::ffi::{CStr, CString};
    let dir = tempdir()?;
    for language in ["en", "zh-CN"] {
        let req = CString::new(
            json!({"root":dir.path(), "workspace":"a".repeat(64),
            "op":"snapshot", "language":language})
            .to_string(),
        )?;
        // SAFETY: req owns the NUL-terminated input. Copy the response before freeing it.
        let result = unsafe {
            let ptr = dayplify_call(req.as_ptr());
            assert!(!ptr.is_null());
            let bytes = CStr::from_ptr(ptr).to_bytes().to_vec();
            dayplify_free(ptr);
            bytes
        };
        let response: Value = serde_json::from_slice(&result)?;
        assert_eq!(response["error_code"], "invalid_workspace");
        assert_eq!(
            response["error"].as_str().unwrap().is_ascii(),
            language == "en"
        );
    }
    Ok(())
}

#[test]
fn native_undo_only_restores_its_own_deletion() -> Result<()> {
    use dayplify_core::bridge::execute;
    let dir = tempdir()?;
    for kind in ["task", "list", "group"] {
        let root = dir.path();
        let created = execute(json!({
            "op":"edit", "root":root, "kind":kind, "changes":{"title":"Keep"}
        }))?;
        let id = &created["id"];
        let change = |deleted: bool, expected: Value| {
            execute(json!({"op":"set_deleted", "root":root, "kind":kind,
                "id":id, "deleted":deleted, "expected":expected}))
        };
        let first = change(true, json!({}))?;
        assert!(first["event"].is_string());
        // Repeating an already committed command must not give a second
        // window permission to undo it.
        assert!(change(true, json!({}))?["event"].is_null());
        let restored = change(false, json!({"deleted":first["event"]}))?;
        assert!(restored["event"].is_string());
        assert!(change(true, json!({}))?["event"].is_null());
        let second = change(true, json!({"deleted":restored["event"]}))?;
        assert!(second["event"].is_string());
        assert_ne!(first["event"], second["event"]);
        let before = execute(json!({"root":root, "op":"snapshot"}))?;
        assert!(change(false, json!({"deleted":first["event"]}))?["event"].is_null());
        assert_eq!(execute(json!({"root":root, "op":"snapshot"}))?, before);
        assert!(change(false, json!({"deleted":second["event"]}))?["event"].is_string());
    }
    Ok(())
}

#[test]
fn native_conflicts_cover_lists_and_groups_as_well_as_tasks() -> Result<()> {
    use dayplify_core::bridge::execute;
    let dir = tempdir()?;
    for kind in ["list", "group", "task"] {
        let created = execute(json!({
            "root":dir.path(), "op":"edit", "kind":kind, "changes":{"title":"Original"}
        }))?;
        for (language, expected) in [
            (
                "zh-CN",
                "此项在编辑时已更新。请先复制要保留的修改，重新打开后再试。",
            ),
            (
                "en",
                "This item changed while you were editing. Copy any edits you want to keep, reopen the item and try again.",
            ),
        ] {
            let error = execute(json!({
                "root":dir.path(), "op":"edit", "kind":kind, "id":created["id"],
                "changes":{"title":"Stale edit"}, "expected":{}, "language":language
            }))
            .unwrap_err();
            assert_eq!(error.to_string(), expected, "{kind} / {language}");
        }
    }
    Ok(())
}

#[test]
fn native_errors_give_localized_context_for_bad_addresses_and_missing_files() -> Result<()> {
    use dayplify_core::bridge::execute;
    let dir = tempdir()?;
    for (language, address, file) in [
        ("zh-Hans", "请输入有效的服务器地址。", "无法读取文件"),
        (
            "en",
            "Enter a valid server address.",
            "Could not read the file.",
        ),
    ] {
        let error = execute(json!({
            "root":dir.path(), "op":"login", "url":"not a URL",
            "username":"demo", "password":"unused", "language":language
        }))
        .unwrap_err();
        assert!(error.to_string().starts_with(address), "{error}");
        let error = execute(json!({
            "root":dir.path(), "op":"preview_import", "path":dir.path().join("missing.json"),
            "language":language
        }))
        .unwrap_err();
        assert!(error.to_string().starts_with(file), "{error}");
    }
    Ok(())
}

#[test]
fn a_new_snapshot_connection_can_read_while_an_edit_is_in_progress() -> Result<()> {
    let root = tempdir()?;
    let mut writer = Store::open(root.path())?;
    writer.edit(Task, None, fields(json!({"title":"Draft"})))?;
    let before = writer.snapshot()?;
    let tx = writer.db.transaction()?;
    tx.execute("UPDATE events SET synced=1", [])?;
    let reader = Store::open(root.path())?;
    assert_eq!(reader.snapshot()?, before);
    tx.commit()?;
    assert_eq!(reader.snapshot()?["pending"], 0);
    Ok(())
}

#[test]
fn list_references_use_the_same_spelling_as_snapshot_ids() -> Result<()> {
    let dir = tempdir()?;
    let mut store = Store::open(dir.path())?;
    let list = store.edit(List, None, fields(json!({"title":"School"})))?;
    let task = store.edit(
        Task,
        None,
        fields(json!({
            "title":"Read", "list":list.simple().to_string().to_uppercase()
        })),
    )?;
    assert_eq!(store.state()?.tasks[&task].fields["list"], json!(list));
    store.edit(List, Some(list), fields(json!({"deleted":true})))?;
    let snapshot = store.snapshot()?;
    assert_eq!(
        snapshot["tasks"][0]["fields"]["list"],
        snapshot["lists"][0]["id"]
    );
    Ok(())
}

#[test]
fn native_snapshots_expose_portable_reminders_without_rewriting_history() -> Result<()> {
    let dir = tempdir()?;
    let mut store = Store::open(dir.path())?;
    store.bind("local", Uuid::new_v4(), false)?;
    let mut expected = std::collections::BTreeMap::new();
    for (raw, portable) in [
        ("2031-01-02t03:04:05z", "2031-01-02T03:04:05Z"),
        ("2031-01-02 03:04:05Z", "2031-01-02T03:04:05Z"),
        (
            "2031-01-02T03:04:05.123456789012Z",
            "2031-01-02T03:04:05.123456789Z",
        ),
        (
            "2029-03-01 09:12:34.1234567+08:00",
            "2029-03-01T09:12:34.123456700+08:00",
        ),
        (
            "2029-03-01T09:12:34.1234567+08:00",
            "2029-03-01T09:12:34.1234567+08:00",
        ),
    ] {
        let id = store.edit(Task, None, fields(json!({"title":raw, "remind":raw})))?;
        expected.insert(id, portable);
    }
    let cleared = store.edit(
        Task,
        None,
        fields(json!({"title":"Cleared", "remind":null})),
    )?;
    let before = store.next_exchange()?.push;
    drop(store);
    let store = Store::open(dir.path())?;
    let snapshot = store.snapshot()?;
    for item in snapshot["tasks"].as_array().unwrap() {
        let id = serde_json::from_value::<Uuid>(item["id"].clone())?;
        let fields = &item["fields"];
        if id == cleared {
            assert_eq!(fields["remind"], Value::Null);
            continue;
        }
        let portable = expected.remove(&id).unwrap();
        assert_eq!(fields["remind"], portable);
        let event = before.iter().find(|op| op.item == id).unwrap();
        assert_eq!(event.changes["remind"], fields["title"]);
        assert_eq!(item["heads"]["remind"], json!(event.id));
        assert_eq!(
            chrono::DateTime::parse_from_rfc3339(fields["title"].as_str().unwrap())?,
            chrono::DateTime::parse_from_rfc3339(portable)?
        );
    }
    assert!(expected.is_empty());
    assert_eq!(store.next_exchange()?.push, before);
    Ok(())
}

#[test]
fn malformed_sync_pages_never_advance_the_cursor_or_clear_pending_edits() -> Result<()> {
    let dir = tempdir()?;
    let mut local = Store::open(dir.path().join("client"))?;
    let mut hub = Store::open(dir.path().join("server"))?;
    local.bind("local", hub.identity()?, false)?;
    local.edit(Task, None, fields(json!({"title":"Pending"})))?;
    let sent = local.next_exchange()?;
    let event = sent.push[0].clone();
    for (cursor, events, more) in [
        (0, vec![], true),
        (0, vec![], false),
        (1, vec![], false),
        (0, vec![event.clone()], false),
        (1, vec![event.clone()], true),
        (1, vec![event.clone(), event.clone()], false),
        (2, vec![event.clone(), event.clone()], false),
    ] {
        let page = Page {
            instance: sent.instance,
            generation: sent.generation,
            cursor,
            events,
            more,
            accepted: None,
        };
        assert!(local.acknowledge(&sent, page).is_err());
        let retry = local.next_exchange()?;
        assert_eq!(retry.after, 0);
        assert_eq!(retry.push, sent.push);
    }
    let mut wrong = hub.exchange(&sent)?;
    wrong.accepted = Some(vec![Uuid::new_v4()]);
    assert!(local.acknowledge(&sent, wrong).is_err());
    assert_eq!(local.next_exchange()?.push, sent.push);
    local.acknowledge(&sent, hub.exchange(&sent)?)?;
    // An older local profile may still have a pending operation the server
    // accepted before this cursor. A deduplicated retry has an empty page.
    local.db.execute("UPDATE events SET synced=0", [])?;
    let retry = local.next_exchange()?;
    let mut legacy = hub.exchange(&retry)?;
    assert!(legacy.events.is_empty());
    legacy.accepted = None;
    local.acknowledge(&retry, legacy)?;
    assert_eq!(local.snapshot()?["pending"], 0);
    Ok(())
}

#[test]
fn a_pulled_copy_also_acknowledges_an_unsent_local_change() -> Result<()> {
    let dir = tempdir()?;
    let mut local = Store::open(dir.path().join("client"))?;
    let mut hub = Store::open(dir.path().join("server"))?;
    local.bind("local", hub.identity()?, false)?;
    local.edit(
        Task,
        None,
        fields(json!({"title":"Accepted before disconnect"})),
    )?;
    let mut sent = local.next_exchange()?;
    hub.exchange(&sent)?;
    sent.push.clear();
    local.acknowledge(&sent, hub.exchange(&sent)?)?;
    assert_eq!(local.snapshot()?["pending"], 0);
    Ok(())
}

#[test]
fn groups_organize_lists_without_owning_their_tasks() -> Result<()> {
    let root = tempdir()?;
    let mut store = Store::open(root.path())?;
    let list = store.edit(List, None, fields(json!({"title":"📚 Books"})))?;
    let task = store.edit(Task, None, fields(json!({"title":"Read","list":list})))?;
    assert_eq!(store.snapshot()?["groups"], json!([]));
    let first = store.edit(Group, None, fields(json!({"title":"School"})))?;
    let other = store.edit(Group, None, fields(json!({"title":"Home"})))?;
    store.edit(List, Some(list), fields(json!({"group":first})))?;
    store.edit(Group, Some(first), fields(json!({"title":"Study"})))?;
    let mut store = Store::open(root.path())?;
    let state = store.state()?;
    assert_eq!(state.groups[&first].fields["title"], "Study");
    assert_eq!(state.lists[&list].fields["group"], json!(first));
    assert_eq!(store.snapshot()?["lists"][0]["list_icon"]["label"], "Books");
    store.edit(List, Some(list), fields(json!({"group":null})))?;
    assert!(store.snapshot()?["lists"][0]["fields"]["group"].is_null());
    store.edit(List, Some(list), fields(json!({"group":other})))?;
    store.edit(Group, Some(other), fields(json!({"deleted":true})))?;
    store.edit(List, Some(list), fields(json!({"title":"Reading"})))?;
    let state = store.state()?;
    assert!(state.lists[&list].fields["group"].is_null());
    assert_eq!(state.tasks[&task].fields["list"], json!(list));
    assert!(state.tasks[&task].deleted_at.is_none());
    store.edit(Group, Some(other), fields(json!({"deleted":false})))?;
    assert_eq!(store.state()?.lists[&list].fields["group"], json!(other));
    Ok(())
}

#[test]
fn only_lists_can_join_live_groups() -> Result<()> {
    let root = tempdir()?;
    let mut store = Store::open(root.path())?;
    let group = store.edit(Group, None, fields(json!({"title":"Work"})))?;
    let list = store.edit(List, None, fields(json!({"title":"Notes","group":group})))?;
    let task = store.edit(Task, None, fields(json!({"title":"Read"})))?;
    let deleted = store.edit(Group, None, fields(json!({"title":"Gone"})))?;
    store.edit(Group, Some(deleted), fields(json!({"deleted":true})))?;
    let before = store.snapshot()?;
    for id in [
        json!(list),
        json!(deleted),
        json!("bad"),
        json!(42),
        json!(Uuid::new_v4()),
    ] {
        assert!(
            store
                .edit(List, Some(list), fields(json!({"group":id})))
                .is_err()
        );
    }
    assert!(
        store
            .edit(Task, Some(task), fields(json!({"group":group})))
            .is_err()
    );
    assert!(
        store
            .edit(Group, Some(group), fields(json!({"group":group})))
            .is_err()
    );
    assert!(
        store
            .edit(Group, Some(group), fields(json!({"list":list})))
            .is_err()
    );
    assert!(
        store
            .edit(Group, None, fields(json!({"title":"  "})))
            .is_err()
    );
    assert_eq!(store.snapshot()?, before);
    Ok(())
}

#[cfg(windows)]
#[test]
fn windows_attachment_persists_at_max_path_and_exports_beyond_it() -> Result<()> {
    use dayplify_core::{bridge::execute, store::digest};
    use std::os::windows::ffi::OsStrExt;

    let dir = tempdir()?;
    let units = |p: &std::path::Path| p.as_os_str().encode_wide().count();
    let padding = 195usize.saturating_sub(units(dir.path()) + 7);
    let root = dir.path().join("p".repeat(padding));
    let bytes = b"invoice";
    let hash = digest(bytes);
    let cached = root.join("files").join(&hash);
    assert!(units(&cached) >= 260);
    let store = Store::open(&root)?;
    store.save_blob(&hash, bytes)?;
    assert_eq!(store.blob(&hash)?, bytes);

    let out = root.join("报销".repeat(40));
    std::fs::create_dir_all(&out)?;
    let dest = out.join("发票.txt");
    assert!(units(&dest) > 260);
    std::fs::write(&dest, b"old")?;
    execute(json!({"op":"export","root":root,"hash":hash,"path":dest}))?;
    assert_eq!(std::fs::read(&dest)?, bytes);
    assert_eq!(std::fs::read_dir(out)?.count(), 1);
    Ok(())
}

#[test]
fn offline_export_reports_a_lost_file_without_overwriting_the_destination() -> Result<()> {
    use dayplify_core::bridge::execute;
    let home = tempdir()?;
    let root = home.path().join("Offline");
    let mut store = Store::open(&root)?;
    let task = store.edit(Task, None, fields(json!({"title":"Travel"})))?;
    let source = home.path().join("receipt.txt");
    let dest = home.path().join("saved.txt");
    std::fs::write(&source, b"original")?;
    std::fs::write(&dest, b"existing")?;
    let hash = store.attach(task, &source)?;
    assert_eq!(store.snapshot()?["cached"], json!([hash]));
    let export = |language| {
        execute(json!({
            "op":"export", "root":root, "workspace":"Offline",
            "hash":hash, "path":dest, "language":language
        }))
    };
    // The picker can stay open after the UI last checked its cache.
    let cache = root.join("files").join(&hash);
    std::fs::rename(&cache, home.path().join("moved"))?;
    let missing = export("en").unwrap_err().to_string();
    assert!(
        missing.starts_with("The local attachment is missing or damaged."),
        "{missing}"
    );
    assert_eq!(std::fs::read(&dest)?, b"existing");
    std::fs::write(&cache, b"damaged!")?;
    let damaged = export("zh").unwrap_err().to_string();
    assert_eq!(damaged, "本机附件缺失或损坏，请恢复原件后重试。");
    assert_eq!(std::fs::read(&dest)?, b"existing");
    store.save_blob(&hash, b"original")?;
    export("en")?;
    assert_eq!(std::fs::read(&dest)?, b"original");
    Ok(())
}

#[test]
fn failed_attachment_write_rolls_back_the_edit() -> Result<()> {
    let root = tempdir()?;
    let mut store = Store::open(root.path())?;
    let task = store.edit(Task, None, fields(json!({"title":"Invoice"})))?;
    let before = store.snapshot()?;
    let path = root.path().join("invoice.txt");
    let bytes = b"invoice";
    std::fs::write(&path, bytes)?;
    let files = root.path().join("files");
    // A directory in the way of the final filename forces atomic rename to fail.
    std::fs::create_dir(files.join(dayplify_core::store::digest(bytes)))?;
    assert!(store.attach(task, &path).is_err());
    assert_eq!(store.snapshot()?, before);
    assert_eq!(std::fs::read_dir(files)?.count(), 1);
    Ok(())
}

#[test]
fn sync_checks_attachment_contents_and_declared_size_before_committing_the_batch() -> Result<()> {
    let dir = tempdir()?;
    let mut client = Store::open(dir.path().join("client"))?;
    let mut server = Store::open(dir.path().join("server"))?;
    client.bind("local", server.identity()?, false)?;
    let id = client.edit(Task, None, fields(json!({"title":"Read"})))?;
    let file = dir.path().join("notes.txt");
    std::fs::write(&file, "hello")?;
    let hash = client.attach(id, &file)?;
    let mut req = client.next_exchange()?;
    std::fs::write(dir.path().join("server/files").join(&hash), "wrong")?;
    assert!(server.exchange(&req).is_err());
    server.save_blob(&hash, b"hello")?;
    let key = req.push[1].changes.keys().next().unwrap().clone();
    req.push[1].changes.get_mut(&key).unwrap()["size"] = json!(4);
    assert!(server.exchange(&req).is_err());
    assert!(server.state()?.tasks.is_empty());
    let retry = client.next_exchange()?;
    client.acknowledge(&retry, server.exchange(&retry)?)?;
    assert_eq!(client.snapshot()?["tasks"], server.snapshot()?["tasks"]);
    Ok(())
}

#[test]
fn completion_time_tracks_only_transitions_to_done() -> Result<()> {
    let root = tempdir()?;
    let mut store = Store::open(root.path())?;
    let id = store.edit(Task, None, fields(json!({"title":"Invoice"})))?;
    let complete = fields(json!({"done":true}));
    store.edit(Task, Some(id), complete.clone())?;
    let first = store.state()?.tasks[&id].updated;
    store.edit(Task, Some(id), fields(json!({"notes":"Paid"})))?;
    let mut store = Store::open(root.path())?;
    assert_eq!(store.snapshot()?["tasks"][0]["completed_at"], first);

    store.edit(Task, Some(id), fields(json!({"done":false})))?;
    assert!(store.snapshot()?["tasks"][0]["completed_at"].is_null());
    store.edit(Task, Some(id), complete)?;
    let task = &store.state()?.tasks[&id];
    assert_eq!(task.completed_at, Some(task.updated));
    assert!(task.updated > first);
    Ok(())
}

#[test]
fn stale_destination_cannot_hide_a_task() -> Result<()> {
    let root = tempdir()?;
    let mut editor = Store::open(root.path())?;
    let mut other = Store::open(root.path())?;
    let list = editor.edit(List, None, fields(json!({"title":"Work"})))?;
    let id = editor.edit(
        Task,
        None,
        fields(json!({"title":"Invoice","list":"inbox"})),
    )?;
    let seen = editor.state()?.tasks[&id].heads.clone();
    other.edit(List, Some(list), fields(json!({"deleted":true})))?;
    let before = editor.snapshot()?;
    assert!(
        editor
            .edit_observed(
                Task,
                Some(id),
                fields(json!({"list":list,"title":"New title"})),
                Some(seen)
            )
            .is_err()
    );
    assert!(
        editor
            .edit(Task, None, fields(json!({"title":"New task","list":list})))
            .is_err()
    );
    assert!(
        editor
            .edit(Task, Some(id), fields(json!({"list":Uuid::new_v4()})))
            .is_err()
    );
    assert_eq!(editor.snapshot()?, before);
    other.edit(List, Some(list), fields(json!({"deleted":false})))?;
    editor.edit(Task, Some(id), fields(json!({"list":list})))?;
    assert_eq!(editor.state()?.tasks[&id].fields["list"], json!(list));
    Ok(())
}

#[test]
fn stale_editor_cannot_save_hidden_edits_after_deletion() -> Result<()> {
    let root = tempdir()?;
    let mut editor = Store::open(root.path())?;
    let mut other = Store::open(root.path())?;
    let list = editor.edit(List, None, fields(json!({"title":"Work"})))?;
    let task = editor.edit(Task, None, fields(json!({"title":"Invoice","list":list})))?;
    let state = editor.state()?;
    let rename = fields(json!({"title":"Renamed"}));
    let delete = fields(json!({"deleted":true}));
    let restore = fields(json!({"deleted":false}));
    let update = |store: &mut Store| {
        store.edit_observed(
            Task,
            Some(task),
            rename.clone(),
            Some(state.tasks[&task].heads.clone()),
        )
    };
    other.edit(Task, Some(task), delete.clone())?;
    let before = editor.snapshot()?;
    assert!(update(&mut editor).is_err());
    let attachment = root.path().join("invoice.txt");
    std::fs::write(&attachment, "invoice")?;
    assert!(editor.attach(task, &attachment).is_err());
    assert_eq!(std::fs::read_dir(root.path().join("files"))?.count(), 0);
    assert_eq!(before, editor.snapshot()?);
    other.edit(Task, Some(task), restore.clone())?;
    other.edit(List, Some(list), delete)?;
    let before = editor.snapshot()?;
    assert!(update(&mut editor).is_err());
    assert!(
        editor
            .edit_observed(
                List,
                Some(list),
                rename.clone(),
                Some(state.lists[&list].heads.clone())
            )
            .is_err()
    );
    assert_eq!(before, editor.snapshot()?);
    other.edit(List, Some(list), restore)?;
    update(&mut editor)?;
    assert_eq!(editor.state()?.tasks[&task].fields["title"], "Renamed");
    Ok(())
}

#[test]
fn restore_task_only_after_its_list_is_available() -> Result<()> {
    let root = tempdir()?;
    let mut store = Store::open(root.path())?;
    let list = store.edit(List, None, fields(json!({"title":"Work"})))?;
    let task = store.edit(Task, None, fields(json!({"title":"Invoice","list":list})))?;
    let remove = fields(json!({"deleted":true}));
    let restore = fields(json!({"deleted":false}));
    store.edit(Task, Some(task), remove.clone())?;
    store.edit(List, Some(list), remove)?;
    assert!(store.edit(Task, Some(task), restore.clone()).is_err());
    assert!(store.state()?.tasks[&task].deleted_at.is_some());
    store.edit(List, Some(list), restore.clone())?;
    store.edit(Task, Some(task), restore)?;
    assert!(store.state()?.tasks[&task].deleted_at.is_none());
    Ok(())
}

fn note(item: Uuid, ms: i64, parent: Option<Uuid>, text: &str) -> Event {
    Event {
        item,
        kind: Task,
        ms,
        id: Uuid::from_u128(ms as u128),
        changes: fields(json!({"notes":text})),
        parents: parent.map(|p| ("notes".into(), p)).into_iter().collect(),
    }
}

#[test]
fn consecutive_offline_edits_keep_the_other_devices_changes() -> Result<()> {
    let item = Uuid::new_v4();
    let mut state = Workspace::default();
    let base = note(item, 1, None, "one\ntwo\nthree\n");
    let left = note(item, 2, Some(base.id), "ONE\ntwo\nthree\n");
    let right = note(item, 3, Some(base.id), "one\ntwo\nTHREE\n");
    let again = note(item, 4, Some(right.id), "one\ntwo\nTHREE!\n");
    for change in [base, left, right, again] {
        state.apply(change)?;
    }
    let task = &state.tasks[&item];
    assert_eq!(task.fields["notes"], "ONE\ntwo\nTHREE!\n");
    assert!(task.conflicts.is_empty());
    Ok(())
}

#[test]
fn appending_a_new_line_keeps_offline_edits_to_existing_lines() -> Result<()> {
    for (base, revised, appended, expected) in [
        ("a\nb\nc", "a\nB\nc", "a\nb\nc\nd", "a\nB\nc\nd"),
        ("a\nb\nc", "a\nb\nC", "a\nb\nc\nd", "a\nb\nC\nd"),
        ("a\nb\n", "a\nB\n", "a\nb\nc\n", "a\nB\nc\n"),
        ("a\r\nb", "a\r\nB", "a\r\nb\r\nc", "a\r\nB\r\nc"),
        ("a\r\nb", "a\nB", "a\r\nb\r\nc", "a\nB\nc"),
        ("a\rb", "a\rB", "a\rb\rc", "a\rB\rc"),
        ("a\rb\r", "a\rB\r", "a\rb\rc\r", "a\rB\rc\r"),
        ("a\r\nb", "a\rB", "a\r\nb\r\nc", "a\nB\nc"),
        ("a\rb", "a\r\nB", "a\rb\rc", "a\nB\nc"),
    ] {
        for (left, right) in [(revised, appended), (appended, revised)] {
            let item = Uuid::new_v4();
            let mut state = Workspace::default();
            let original = note(item, 1, None, base);
            let first = note(item, 2, Some(original.id), left);
            let second = note(item, 3, Some(original.id), right);
            for event in [original, first, second] {
                state.apply(event)?;
            }
            let task = &state.tasks[&item];
            assert_eq!(task.fields["notes"], expected, "{left:?} and {right:?}");
            assert!(task.conflicts.is_empty());
            state.apply(note(item, 4, Some(task.heads["notes"]), "edited again"))?;
            assert!(state.tasks[&item].conflicts.is_empty());
        }
    }
    Ok(())
}

#[test]
fn appending_does_not_silently_combine_competing_edits() -> Result<()> {
    for (base, left, right) in [
        ("a\nb", "a\nb\none", "a\nb\ntwo"),
        ("a\nb", "a\nb extra", "a\nB"),
        ("a\nb", "a\nb\nb", "a\nB"),
        ("a\nb", "a\nb\nc", "a"),
        ("a\rb", "a\rb\rone", "a\rb\rtwo"),
        ("a\rb", "a\rb extra", "a\rB"),
        ("a\rb", "a\rb\rb", "a\rB"),
        ("a\rb", "a\rb\rc", "a"),
    ] {
        let mut state = Workspace::default();
        let item = Uuid::new_v4();
        let original = note(item, 1, None, base);
        let first = note(item, 2, Some(original.id), left);
        let second = note(item, 3, Some(original.id), right);
        for event in [original, first, second] {
            state.apply(event)?;
        }
        let task = &state.tasks[&item];
        assert_eq!(task.fields["notes"], right);
        assert_eq!(task.conflicts[0]["value"], left);
    }
    Ok(())
}

#[test]
fn independent_edits_to_repeated_lines_keep_their_positions() -> Result<()> {
    for line in ["Pending", ""] {
        for (base_eol, left_eol, right_eol) in [
            ("\n", "\n", "\n"),
            ("\r\n", "\n", "\r\n"),
            ("\r\n", "\r\n", "\n"),
            ("\r\n", "\n", "\n"),
        ] {
            let item = Uuid::new_v4();
            let mut state = Workspace::default();
            let base = note(item, 1, None, &format!("{line}{base_eol}").repeat(3));
            let first = note(
                item,
                2,
                Some(base.id),
                &["LEFT", line, line, ""].join(left_eol),
            );
            let second = note(
                item,
                3,
                Some(base.id),
                &[line, "RIGHT", line, ""].join(right_eol),
            );
            for event in [base, first, second] {
                state.apply(event)?;
            }
            let task = &state.tasks[&item];
            assert_eq!(task.fields["notes"], format!("LEFT\nRIGHT\n{line}\n"));
            assert!(task.conflicts.is_empty());
        }
    }
    Ok(())
}

#[test]
fn replacing_one_line_with_text_already_in_the_note_is_not_a_move() -> Result<()> {
    for (base_text, left, right, expected) in [
        (
            "Done\nDone\nTodo\n",
            "Todo\nDone\nTodo\n",
            "Done\nTodo\nTodo\n",
            "Todo\nTodo\nTodo\n",
        ),
        (
            "Done\nTodo\n",
            "Todo\nTodo\n",
            "Done\nDone\n",
            "Todo\nDone\n",
        ),
    ] {
        let item = Uuid::new_v4();
        let mut state = Workspace::default();
        let base = note(item, 1, None, base_text);
        let first = note(item, 2, Some(base.id), left);
        let second = note(item, 3, Some(base.id), right);
        for event in [base, first, second] {
            state.apply(event)?;
        }
        assert_eq!(state.tasks[&item].fields["notes"], expected);
        assert!(state.tasks[&item].conflicts.is_empty());
    }
    Ok(())
}

#[test]
fn three_offline_replacements_keep_their_rows_even_when_two_look_like_a_swap() -> Result<()> {
    let versions = [
        "Todo\nTodo\nTodo\nTodo\n",
        "Done\nDone\nTodo\nTodo\n",
        "Done\nTodo\nDone\nTodo\n",
    ];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut state = Workspace::default();
        let item = Uuid::new_v4();
        let base = note(item, 1, None, "Done\nTodo\nTodo\nTodo\n");
        let parent = base.id;
        state.apply(base)?;
        for (i, version) in order.into_iter().enumerate() {
            state.apply(note(item, 2 + i as i64, Some(parent), versions[version]))?;
        }
        let task = &state.tasks[&item];
        assert_eq!(
            task.fields["notes"], "Todo\nDone\nDone\nTodo\n",
            "{order:?}"
        );
        assert!(task.conflicts.is_empty(), "{order:?}");
    }
    Ok(())
}

#[test]
fn a_follow_up_to_the_previous_three_device_merge_keeps_its_last_line() -> Result<()> {
    let mut state = Workspace::default();
    let item = Uuid::new_v4();
    let base = note(item, 1, None, "Done\nTodo\nTodo\nTodo\n\nHi\n");
    let parent = base.id;
    state.apply(base)?;
    // The previous client displayed a duplicate Todo when folding events 2–4.
    let prior = Uuid::parse_str("681b0126-4ed6-8c4f-928d-6c0680de60c0")?;
    let mut next = note(
        item,
        5,
        Some(prior),
        "Todo\nDone\nTodo\nDone\nTodo\n\nBye\n",
    );
    for (i, text) in [
        "Todo\nTodo\nTodo\nTodo\n\nHi\n",
        "Done\nDone\nTodo\nTodo\n\nHi\n",
        "Done\nTodo\nDone\nTodo\n\nHi\n",
    ]
    .into_iter()
    .enumerate()
    {
        let event = note(item, 2 + i as i64, Some(parent), text);
        next.parents.insert(format!("@notes:{i}"), event.id);
        state.apply(event)?;
    }
    state.apply(next)?;
    assert_eq!(
        state.tasks[&item].fields["notes"],
        "Todo\nDone\nDone\nTodo\n\nBye\n"
    );
    assert!(state.tasks[&item].conflicts.is_empty());
    Ok(())
}

#[test]
fn follow_up_to_a_previous_repeated_line_merge_keeps_the_corrected_positions() -> Result<()> {
    let item = Uuid::new_v4();
    let base = note(item, 1, None, "Pending\r\nPending\r\nPending\r\n\r\nHi\r\n");
    let first = note(item, 2, Some(base.id), "LEFT\nPending\nPending\n\nHi\n");
    let second = note(
        item,
        3,
        Some(base.id),
        "Pending\r\nRIGHT\r\nPending\r\n\r\nHi\r\n",
    );
    // A device running the former LF-normalizing merge edited only the last
    // line of its six-line result. The spurious second line should stay gone.
    let prior = Uuid::parse_str("ee5e554c-bd83-82f7-8c50-b64c269687df")?;
    let mut next = note(
        item,
        4,
        Some(prior),
        "LEFT\nPending\nRIGHT\nPending\n\nBye\n",
    );
    next.parents.insert("@notes:0".into(), first.id);
    next.parents.insert("@notes:1".into(), second.id);
    let mut state = Workspace::default();
    for event in [base, first, second, next] {
        state.apply(event)?;
    }
    assert_eq!(
        state.tasks[&item].fields["notes"],
        "LEFT\nRIGHT\nPending\n\nBye\n"
    );
    assert!(state.tasks[&item].conflicts.is_empty());
    Ok(())
}

#[test]
fn editing_a_legacy_mixed_line_ending_merge_keeps_late_changes() -> Result<()> {
    let item = Uuid::new_v4();
    let base = note(item, 1, None, "a\r\nb\r\nc");
    let first = note(item, 2, Some(base.id), "A\nb\nc");
    let second = note(item, 3, Some(base.id), "a\r\nB\r\nc");
    let late = note(item, 4, Some(first.id), "A\nb\nC");
    // The previous merge algorithm produced "A\nB\r\nc" from events 2 and 3.
    // An offline device edited that exact revision before receiving event 4.
    let legacy = Uuid::parse_str("c0ff6649-1106-82e9-8c31-1fcdb3ff8775")?;
    let mut next = note(item, 5, Some(legacy), "A\nB2\nc");
    next.parents.insert("@notes:0".into(), first.id);
    next.parents.insert("@notes:1".into(), second.id);
    let mut state = Workspace::default();
    for event in [base, first, second, late, next] {
        state.apply(event)?;
    }
    assert_eq!(state.tasks[&item].fields["notes"], "A\nB2\nC");
    assert!(state.tasks[&item].conflicts.is_empty());
    Ok(())
}

#[test]
fn a_merge_with_consistent_crlf_keeps_the_original_line_endings() -> Result<()> {
    let item = Uuid::new_v4();
    let mut state = Workspace::default();
    let base = note(item, 1, None, "a\r\nb\r\nc");
    let first = note(item, 2, Some(base.id), "A\r\nb\r\nc");
    let second = note(item, 3, Some(base.id), "a\r\nB\r\nc");
    for event in [base, first, second] {
        state.apply(event)?;
    }
    assert_eq!(state.tasks[&item].fields["notes"], "A\r\nB\r\nc");
    Ok(())
}

#[test]
fn carriage_return_notes_merge_independent_rows_across_editors() -> Result<()> {
    let endings = ["\r", "\r\n", "\n"];
    for source in endings {
        for a in endings {
            for b in endings {
                let item = Uuid::new_v4();
                let base = note(item, 1, None, &["train", "hotel", "museum"].join(source));
                let left = note(
                    item,
                    2,
                    Some(base.id),
                    &["TRAIN", "hotel", "museum"].join(a),
                );
                let right = note(
                    item,
                    3,
                    Some(base.id),
                    &["train", "HOTEL", "museum"].join(b),
                );
                let mut state = Workspace::default();
                for event in [base, left, right] {
                    state.apply(event)?;
                }
                let task = &state.tasks[&item];
                let text = task.fields["notes"].as_str().unwrap();
                assert_eq!(
                    text.replace("\r\n", "\n").replace('\r', "\n"),
                    "TRAIN\nHOTEL\nmuseum",
                    "endings: {source:?}, {a:?}, {b:?}"
                );
                if source == a && a == b {
                    assert_eq!(text, ["TRAIN", "HOTEL", "museum"].join(source));
                }
                assert!(task.conflicts.is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn carriage_return_notes_keep_competing_edits_to_the_same_row() -> Result<()> {
    let item = Uuid::new_v4();
    let base = note(item, 1, None, "a\rb\rc");
    let first = note(item, 2, Some(base.id), "a\rB\rc");
    let second = note(item, 3, Some(base.id), "a\rX\rc");
    let mut state = Workspace::default();
    for event in [base, first, second] {
        state.apply(event)?;
    }
    let task = &state.tasks[&item];
    assert_eq!(task.fields["notes"], "a\rX\rc");
    assert_eq!(task.conflicts.len(), 1);
    assert_eq!(task.conflicts[0]["value"], "a\rB\rc");
    Ok(())
}

#[test]
fn line_ending_changes_keep_real_conflicts_and_independent_edits() -> Result<()> {
    let item = Uuid::new_v4();
    let base = note(item, 1, None, "a\r\nb\r\nc");
    let first = note(item, 2, Some(base.id), "A\r\nB\r\nc");
    let second = note(item, 3, Some(base.id), "a\nX\nC");
    let mut state = Workspace::default();
    for event in [base, first, second] {
        state.apply(event)?;
    }
    let task = &state.tasks[&item];
    assert_eq!(task.fields["notes"], "A\nX\nC");
    assert_eq!(task.conflicts.len(), 1);
    assert_eq!(task.conflicts[0]["value"], "A\r\nB\r\nc");
    Ok(())
}

#[test]
fn oversized_note_merge_keeps_both_editable_versions() -> Result<()> {
    let item = Uuid::new_v4();
    let mut state = Workspace::default();
    let base = note(item, 1, None, "one\ntwo\nthree\n");
    let a = format!("{}\ntwo\nthree\n", "A".repeat(60_000));
    let b = format!("one\ntwo\n{}\n", "B".repeat(60_000));
    let left = note(item, 2, Some(base.id), &a);
    let right = note(item, 3, Some(base.id), &b);
    for change in [base, left, right] {
        change.validate()?;
        state.apply(change)?;
    }
    let task = &state.tasks[&item];
    assert_eq!(task.fields["notes"], b);
    assert_eq!(task.conflicts[0]["value"], a);
    Event::validate_fields(&Task, &task.fields)?;
    Ok(())
}

#[test]
fn merged_note_has_its_own_revision_and_can_be_edited() -> Result<()> {
    let item = Uuid::new_v4();
    let mut state = Workspace::default();
    let base = note(item, 1, None, "one\ntwo\nthree\n");
    let left = note(item, 2, Some(base.id), "ONE\ntwo\nthree\n");
    let right = note(item, 3, Some(base.id), "one\ntwo\nTHREE\n");
    let unmerged = right.id;
    for change in [base, left, right] {
        state.apply(change)?;
    }
    let merged = state.tasks[&item].heads["notes"];
    assert_ne!(merged, unmerged);
    // A user who saw the merge can deliberately undo one side of it.
    state.apply(note(item, 4, Some(merged), "one\ntwo\nTHREE\n"))?;
    assert_eq!(state.tasks[&item].fields["notes"], "one\ntwo\nTHREE\n");
    assert!(state.tasks[&item].conflicts.is_empty());
    Ok(())
}
