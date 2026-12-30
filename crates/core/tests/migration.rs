use anyhow::Result;
use dayplify_core::{bridge::execute, store::Store};
use serde_json::{Value, json};
use tempfile::tempdir;

const SAMPLE: &str = include_str!("../../../samples/graph-todo.json");

fn import(store: &Store, doc: &Value) -> Result<Value> {
    let root = std::path::PathBuf::from(store.db.path().unwrap());
    let root = root.parent().unwrap();
    let preview = execute(json!({"op":"preview_graph","root":root,"snapshot":doc}))?;
    execute(json!({"op":"confirm_graph","root":root,"snapshot":doc,"proof":preview["proof"]}))
}

#[test]
fn decimal_graph_metadata_survives_reopen_and_sync_retry() -> Result<()> {
    let root = tempdir()?;
    let profile = root.path().join("local");
    let mut hub = Store::open(root.path().join("hub"))?;
    let mut local = Store::open(&profile)?;
    local.bind("local", hub.identity()?, false)?;
    let doc = serde_json::from_str(
        r#"{"value":[{"id":"places", "displayName":"Places", "tasks":[{
        "id":"a", "title":"Visit", "status":"notStarted",
        "extension":{"longitude":90.123456789012345}
    }]}]}"#,
    )?;
    import(&local, &doc)?;
    drop(local);
    let mut local = Store::open(&profile)?;
    let sent = local.next_exchange()?;
    // Lose the first reply, then send the same operations again over JSON.
    hub.exchange(&serde_json::from_slice(&serde_json::to_vec(&sent)?)?)?;
    let retry = local.next_exchange()?;
    let page = hub.exchange(&serde_json::from_slice(&serde_json::to_vec(&retry)?)?)?;
    local.acknowledge(&retry, page)?;
    assert_eq!(local.snapshot()?["pending"], 0);
    assert_eq!(
        sent.push[1].changes["graph"]["source"],
        doc["value"][0]["tasks"][0]
    );
    Ok(())
}

#[test]
fn import_preview_is_bound_to_its_destination_workspace() -> Result<()> {
    let dir = tempdir()?;
    let offline = dir.path().join("offline");
    let account = dir.path().join("account");
    let snapshot: Value = serde_json::from_str(SAMPLE)?;
    let preview = execute(json!({"op":"preview_graph","root":offline,"snapshot":snapshot}))?;
    let confirm = |root: &std::path::Path| {
        execute(
            json!({"op":"confirm_graph","root":root,"snapshot":snapshot,"proof":preview["proof"]}),
        )
    };
    assert!(confirm(&account).is_err());
    assert_eq!(Store::open(&account)?.snapshot()?["pending"], 0);
    assert_eq!(std::fs::read_dir(account.join("files"))?.count(), 0);
    assert_eq!(confirm(&offline)?, preview);
    Ok(())
}

#[test]
fn import_does_not_create_hidden_tasks_in_a_deleted_list() -> Result<()> {
    use dayplify_core::model::Entity::List;
    let dir = tempdir()?;
    let root = dir.path();
    let mut store = Store::open(root)?;
    let snapshot: Value = serde_json::from_str(SAMPLE)?;
    let mut initial = snapshot.clone();
    initial["value"][0]["tasks"] = json!([]);
    import(&store, &initial)?;
    let list = *store.state()?.lists.keys().next().unwrap();
    let preview = execute(json!({"op":"preview_graph","root":root,"snapshot":snapshot}))?;
    store.edit(
        List,
        Some(list),
        serde_json::from_value(json!({"deleted":true}))?,
    )?;
    let stale = execute(
        json!({"op":"confirm_graph","root":root,"snapshot":snapshot,"proof":preview["proof"]}),
    );
    assert!(stale.is_err());
    let skipped = import(&store, &snapshot)?;
    assert_eq!(skipped["summary"]["tasks"], 0);
    assert_eq!(skipped["summary"]["skipped"], 3);
    assert_eq!(
        skipped["summary"]["warnings"]["目标清单已删除，已跳过新任务。请先恢复清单再导入。"],
        2
    );
    let zh =
        execute(json!({"op":"preview_graph","root":root,"snapshot":snapshot,"language":"zh-CN"}))?;
    assert_eq!(zh["proof"], skipped["proof"]);
    assert_eq!(
        zh["summary"]["warnings"]["目标列表已删除，已跳过新任务。请先恢复列表再导入。"],
        2
    );
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);
    assert!(store.state()?.tasks.is_empty());

    // A mixed batch can still import other lists. Windows may supply files
    // from the cache after previewing, which must replace the original proof.
    let mut mixed = snapshot.clone();
    let mut other = snapshot["value"][0].clone();
    other["id"] = json!("other-list");
    let attachment = other["tasks"][0]
        .as_object_mut()
        .unwrap()
        .remove("attachments")
        .unwrap();
    mixed["value"].as_array_mut().unwrap().push(other);
    let preview_en = |doc: &Value| {
        execute(json!({"op":"preview_graph","root":root,"language":"en","snapshot":doc}))
    };
    let before_files = preview_en(&mixed)?;
    mixed["value"][1]["tasks"][0]["attachments"] = attachment;
    let after_files = preview_en(&mixed)?;
    assert_ne!(before_files["proof"], after_files["proof"]);
    assert_eq!(after_files["summary"]["tasks"], 2);
    assert_eq!(after_files["summary"]["attachments"], 1);
    assert_eq!(after_files["summary"]["skipped"], 3);
    assert!(after_files["summary"]["warnings"].to_string().is_ascii());
    let confirm = |report: &Value| {
        execute(json!({"op":"confirm_graph","root":root,"snapshot":mixed,"proof":report["proof"]}))
    };
    assert!(confirm(&before_files).is_err());
    assert!(store.state()?.tasks.is_empty());
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);
    confirm(&after_files)?;
    assert_eq!(store.state()?.tasks.len(), 2);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 1);

    store.edit(
        List,
        Some(list),
        serde_json::from_value(json!({"deleted":false}))?,
    )?;
    assert_eq!(import(&store, &snapshot)?["summary"]["tasks"], 2);
    assert_eq!(store.state()?.tasks.len(), 4);
    Ok(())
}

#[test]
fn independent_import_of_the_same_items_cannot_revert_local_edits_on_sync() -> Result<()> {
    use dayplify_core::model::Entity::{List, Task};
    let dir = tempdir()?;
    let mut local = Store::open(dir.path().join("local"))?;
    let mut hub = Store::open(dir.path().join("hub"))?;
    local.bind("local", hub.identity()?, false)?;
    let doc = json!({"value":[{"id":"work","displayName":"Work","tasks":[
        {"id":"invoice","title":"Invoice","status":"completed",
         "body":{"content":"one\ntwo\nthree\n"},
         "completedDateTime":{"dateTime":"2025-05-06T04:00:00Z"}}
    ]}]});
    import(&local, &doc)?;
    let mut duplicate = local.next_exchange()?;
    let list = duplicate.push[0].item;
    let task = duplicate.push[1].item;
    local.edit(
        List,
        Some(list),
        serde_json::from_value(json!({"title":"Office"}))?,
    )?;
    local.edit(
        Task,
        Some(task),
        serde_json::from_value(
            json!({"title":"Recheck invoice","done":false,"notes":"ONE\ntwo\nthree\n"}),
        )?,
    )?;
    let before = local.state()?;
    let request = local.next_exchange()?;
    local.acknowledge(&request, hub.exchange(&request)?)?;

    // The other device imported offline later. Graph items without a source
    // creation date use each device's import time and a fresh operation ID.
    for event in &mut duplicate.push {
        event.id = uuid::Uuid::new_v4();
        event.ms = before.lists[&list].updated.max(before.tasks[&task].updated) + 1;
    }
    hub.exchange(&duplicate)?;
    let request = local.next_exchange()?;
    local.acknowledge(&request, hub.exchange(&request)?)?;
    let after = local.state()?;
    assert_eq!(after.lists[&list].fields["title"], "Office");
    assert_eq!(after.tasks[&task].fields["title"], "Recheck invoice");
    assert_eq!(after.tasks[&task].fields["done"], false);
    assert_eq!(after.tasks[&task].completed_at, None);
    assert_eq!(
        serde_json::to_value(&before)?,
        serde_json::to_value(&after)?
    );
    assert_eq!(
        serde_json::to_value(hub.state()?)?,
        serde_json::to_value(after)?
    );

    // A later offline note from the other device names its own import as the base.
    let other = &duplicate.push[1];
    duplicate.push = vec![dayplify_core::model::Event {
        id: uuid::Uuid::new_v4(),
        item: task,
        kind: Task,
        ms: other.ms + 1,
        changes: serde_json::from_value(json!({"notes":"one\ntwo\nTHREE\n"}))?,
        parents: [("notes".to_owned(), other.id)].into(),
    }];
    hub.exchange(&duplicate)?;
    let request = local.next_exchange()?;
    local.acknowledge(&request, hub.exchange(&request)?)?;
    let merged = local.state()?;
    assert_eq!(merged.tasks[&task].fields["notes"], "ONE\ntwo\nTHREE\n");
    assert!(merged.tasks[&task].conflicts.is_empty());
    Ok(())
}

#[test]
fn recovery_can_republish_an_independent_import_without_the_other_devices_file() -> Result<()> {
    use dayplify_core::{model::Entity::Task, store::put_setting};
    let dir = tempdir()?;
    let mut hub = Store::open(dir.path().join("hub"))?;
    let mut owner = Store::open(dir.path().join("owner"))?;
    let mut peer = Store::open(dir.path().join("peer"))?;
    let full: Value = serde_json::from_str(SAMPLE)?;
    let mut light = full.clone();
    light["value"][0]["tasks"][0]["attachments"] = json!([]);
    for (device, source) in [(&mut owner, &full), (&mut peer, &light)] {
        device.bind("local", hub.identity()?, false)?;
        import(device, source)?;
    }
    let op = owner.next_exchange()?.push.remove(1);
    let task = op.item;
    let hash = op.files().next().unwrap();
    let round = |client: &mut Store, hub: &mut Store| -> Result<()> {
        let req = client.next_exchange()?;
        for hash in req.push.iter().flat_map(|op| op.files()) {
            hub.save_blob(hash, &client.blob(hash)?)?;
        }
        client.acknowledge(&req, hub.exchange(&req)?)
    };
    round(&mut owner, &mut hub)?;
    round(&mut peer, &mut hub)?;
    assert!(peer.blob(hash).is_err());
    peer.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"notes":"Paid"}))?,
    )?;

    // Roll back to a backup from before either import. Both devices have
    // valid creation records, but only the original importer has the file.
    let mut restored = Store::open(dir.path().join("restored"))?;
    put_setting(&restored.db, "identity", &hub.identity()?.to_string())?;
    put_setting(
        &restored.db,
        "generation",
        &uuid::Uuid::new_v4().to_string(),
    )?;
    peer.reconcile(restored.generation()?)?;
    for _ in 0..3 {
        round(&mut peer, &mut restored)?;
    }
    let state = restored.state()?;
    assert!(state.tasks.contains_key(&task));
    assert_eq!(state.tasks[&task].fields["notes"], "Paid");
    assert_eq!(peer.snapshot()?["pending"], 1);
    assert_eq!(peer.waiting()?, 1);
    owner.reconcile(restored.generation()?)?;
    round(&mut owner, &mut restored)?;
    round(&mut owner, &mut restored)?;
    round(&mut peer, &mut restored)?;
    assert_eq!(peer.snapshot()?["pending"], 0);
    assert_eq!(restored.blob(hash)?, owner.blob(hash)?);
    assert_eq!(peer.snapshot()?["tasks"], restored.snapshot()?["tasks"]);
    Ok(())
}

#[test]
fn original_fields_and_completion_times_survive_sync() -> Result<()> {
    let home = tempdir()?;
    let mut local = Store::open(home.path())?;
    let peer = tempdir()?;
    let mut remote = Store::open(peer.path())?;
    local.bind("local", remote.identity()?, false)?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    let list = &mut doc["value"][0];
    list["extension"] = json!({"custom":true});
    let task = &mut list["tasks"][1];
    task["categories"] = json!(["Travel"]);
    task["recurrence"] = json!({"pattern":{"type":"daily"}});
    task["linkedResources"] = json!([{"id":"link","webUrl":"https://example.org"}]);
    task["completedDateTime"] =
        json!({"dateTime":"2026-11-03T09:30:00.1234567","timeZone":"China Standard Time"});
    task["custom"] = json!({"nested":[false, 1, null]});
    import(&local, &doc)?;
    let request = local.next_exchange()?;
    for hash in request.push.iter().flat_map(|event| event.files()) {
        remote.save_blob(hash, &local.blob(hash)?)?;
    }
    let page = remote.exchange(&request)?;
    let list = &page.events[0].changes["graph"]["source"];
    assert_eq!(list["extension"]["custom"], true);
    assert!(list.get("tasks").is_none());
    let attachment = &page.events[1].changes["graph"]["source"]["attachments"][0];
    assert!(attachment.get("contentBytes").is_none());
    assert_eq!(
        attachment["id"],
        doc["value"][0]["tasks"][0]["attachments"][0]["id"]
    );
    assert_eq!(
        page.events[2].changes["graph"]["source"],
        doc["value"][0]["tasks"][1]
    );
    local.acknowledge(&request, page)?;
    assert_eq!(local.snapshot()?["tasks"], remote.snapshot()?["tasks"]);
    let state = remote.state()?;
    let completed = state
        .tasks
        .values()
        .find(|t| t.fields["done"] == true)
        .unwrap();
    assert!(!completed.fields.contains_key("graph"));
    let expected = chrono::DateTime::parse_from_rfc3339("2026-11-03T01:30:00.123Z")?;
    assert_eq!(completed.completed_at, Some(expected.timestamp_millis()));
    Ok(())
}

#[test]
fn old_imports_can_gain_metadata_without_overwriting_local_edits() -> Result<()> {
    use dayplify_core::model::Entity::Task;
    let home = tempdir()?;
    let mut store = Store::open(home.path())?;
    let doc: Value = serde_json::from_str(SAMPLE)?;
    import(&store, &doc)?;
    // Simulate the single creation event per record written by older versions.
    store.db.execute(
        "UPDATE events SET body=json_remove(body,'$.changes.graph')",
        [],
    )?;
    let state = store.state()?;
    let id = state
        .tasks
        .values()
        .find(|t| t.fields["done"] == true)
        .unwrap()
        .id;
    assert_eq!(state.tasks[&id].completed_at, None);
    store.edit(
        Task,
        Some(id),
        serde_json::from_value(json!({"title":"Local title"}))?,
    )?;
    let before = store.state()?;
    let report = import(&store, &doc)?;
    assert_eq!(report["summary"]["backfilled"], 3);
    assert_eq!(report["summary"]["tasks"], 0);
    let after = store.state()?;
    assert_eq!(after.tasks[&id].fields, before.tasks[&id].fields);
    assert_eq!(after.tasks[&id].updated, before.tasks[&id].updated);
    assert!(after.tasks[&id].completed_at.is_some());
    assert_eq!(import(&store, &doc)?["summary"]["skipped"], 3);

    store.db.execute(
        "DELETE FROM events WHERE json_type(body,'$.changes.graph') IS NOT NULL",
        [],
    )?;
    store.edit(
        Task,
        Some(id),
        serde_json::from_value(json!({"done":false}))?,
    )?;
    import(&store, &doc)?;
    assert_eq!(store.state()?.tasks[&id].completed_at, None);
    assert_eq!(store.state()?.tasks[&id].fields["done"], false);
    Ok(())
}

#[test]
fn large_source_and_ambiguous_wall_time_are_retained_without_guessing() -> Result<()> {
    let home = tempdir()?;
    let store = Store::open(home.path())?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    let task = &mut doc["value"][0]["tasks"][1];
    task["extension"] = json!("x".repeat(250_000));
    task["completedDateTime"] =
        json!({"dateTime":"2026-11-01T01:30:00","timeZone":"America/Los_Angeles"});
    let result = import(&store, &doc)?;
    assert_eq!(result["summary"]["warnings"].as_object().unwrap().len(), 1);
    assert!(
        store
            .state()?
            .tasks
            .values()
            .all(|t| t.completed_at.is_none())
    );
    let raw: String = store.db.query_row(
        "SELECT body FROM events ORDER BY seq DESC LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let event: dayplify_core::model::Event = serde_json::from_str(&raw)?;
    let bytes = store.blob(event.files().next().unwrap())?;
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes)?,
        doc["value"][0]["tasks"][1]
    );
    Ok(())
}

#[test]
fn graph_snapshot_requires_confirmation_and_shares_file_import_ids() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let snapshot: Value = serde_json::from_str(SAMPLE)?;
    let preview = execute(json!({"op":"preview_graph","root":root,"snapshot":snapshot}))?;
    let confirm = |data: &Value| {
        execute(json!({"op":"confirm_graph","root":root,"snapshot":data,"proof":preview["proof"]}))
    };
    let local = Store::open(root)?;
    assert_eq!(preview["summary"]["tasks"], 2);
    assert_eq!(preview["summary"]["attachments"], 1);
    assert_eq!(local.snapshot()?["pending"], 0);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);

    let mut changed = snapshot.clone();
    changed["value"][0]["tasks"][0]["title"] = json!("Changed without affecting totals");
    assert!(confirm(&changed).is_err());
    assert!(execute(json!({"op":"confirm_graph","root":root,"snapshot":snapshot})).is_err());
    assert_eq!(local.snapshot()?["pending"], 0);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);

    assert_eq!(confirm(&snapshot)?, preview);
    assert_eq!(local.state()?.tasks.len(), 2);
    assert_eq!(local.snapshot()?["pending"], 3);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 1);
    assert!(confirm(&snapshot).is_err());
    let path = root.join("sample.json");
    std::fs::write(&path, SAMPLE)?;
    let repeat = execute(json!({"op":"preview_import","path":path,"root":root}))?;
    assert_eq!(repeat["summary"]["skipped"], 3);
    assert_eq!(repeat["summary"]["tasks"], 0);

    // Paging markers on already-known tasks must still invalidate the snapshot.
    changed["value"][0]["tasks"][0]["attachments@odata.nextLink"] = json!("next");
    assert!(execute(json!({"op":"preview_graph","root":root,"snapshot":changed})).is_err());
    assert_eq!(local.snapshot()?["pending"], 3);
    Ok(())
}

#[test]
fn saved_snapshot_and_online_import_share_identity_across_edits_and_deletions() -> Result<()> {
    use dayplify_core::model::Entity::{List, Task};

    let home = tempdir()?;
    let root = home.path();
    let mut store = Store::open(root)?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    let path = root.join("saved-todo.json");
    let preview = || execute(json!({"op":"preview_import","root":root,"path":path}));
    let confirm = |p: &Value| {
        execute(json!({"op":"confirm_import","root":root,"path":path,"proof":p["proof"]}))
    };

    // A file preview opened before the online import must not add a second copy.
    std::fs::write(&path, serde_json::to_vec(&doc)?)?;
    let stale = preview()?;
    import(&store, &doc)?;
    assert!(confirm(&stale).is_err());
    let original = store.state()?;
    let list = *original.lists.keys().next().unwrap();
    for task in original.tasks.values() {
        let change = if task.fields["done"] == true {
            json!({"deleted":true})
        } else {
            json!({"title":"Edited locally","list":"inbox"})
        };
        store.edit(Task, Some(task.id), serde_json::from_value(change)?)?;
    }
    store.edit(
        List,
        Some(list),
        serde_json::from_value(json!({"title":"Renamed locally"}))?,
    )?;
    let edited = store.state()?;
    let pending = store.snapshot()?["pending"].as_u64().unwrap();

    // A changed remote attachment on an existing task must not be installed.
    // A different task with the same title, steps and attachment is still new.
    let tasks = doc["value"][0]["tasks"].as_array_mut().unwrap();
    let mut new_task = tasks[0].clone();
    new_task["id"] = json!("new-id");
    tasks[0]["attachments"][0]["contentBytes"] = json!("Q2hhbmdlZA==");
    tasks.insert(0, new_task);
    std::fs::write(&path, serde_json::to_vec_pretty(&doc)?)?;
    let mixed = preview()?;
    assert_eq!(mixed["summary"]["lists"], 0);
    assert_eq!(mixed["summary"]["skipped"], 3);
    assert_eq!(mixed["summary"]["tasks"], 1);
    assert_eq!(mixed["summary"]["steps"], 2);
    assert_eq!(mixed["summary"]["attachments"], 1);
    assert_eq!(confirm(&mixed)?, mixed);
    let after = store.state()?;
    assert_eq!(after.tasks.len(), 3);
    assert_eq!(after.lists[&list].fields, edited.lists[&list].fields);
    for (id, task) in &edited.tasks {
        assert_eq!(after.tasks[id].fields, task.fields);
        assert_eq!(after.tasks[id].deleted_at, task.deleted_at);
    }

    let again = import(&store, &doc)?;
    assert_eq!(again["summary"]["skipped"], 4);
    assert_eq!(again["summary"]["attachments"], 0);
    assert_eq!(confirm(&preview()?)?["summary"], again["summary"]);
    assert_eq!(store.snapshot()?["pending"], pending + 1);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 1);
    Ok(())
}

#[test]
fn graph_snapshot_rejects_invalid_or_partial_data() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let preview = |snapshot: Value| {
        execute(json!({"op":"preview_graph","root":root,"snapshot":snapshot,"language":"en"}))
    };
    assert!(preview(json!(SAMPLE)).is_err());
    assert!(preview(json!({"value":[], "@odata.nextLink":"next"})).is_err());
    let mut partial: Value = serde_json::from_str(SAMPLE)?;
    partial["value"][0]["tasks@odata.nextLink"] = json!("next");
    assert!(preview(partial).is_err());
    let mut request =
        json!({"op":"preview_graph","root":root,"language":"en","snapshot":{"value":[]}});
    request["snapshot"]["padding"] = Value::String("x".repeat(64 * 1024 * 1024));
    assert_eq!(
        execute(request).unwrap_err().to_string(),
        "The import data must be 64 MiB or smaller."
    );
    assert_eq!(Store::open(root)?.snapshot()?["pending"], 0);
    Ok(())
}

#[test]
fn invalid_children_in_a_repeated_task_cannot_slip_into_a_mixed_import() -> Result<()> {
    let root = tempdir()?;
    let store = Store::open(root.path())?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    import(&store, &doc)?;
    let before = store.snapshot()?;
    doc["value"][0]["tasks"][1]["id"] = json!("new");
    let preview =
        |doc: &Value| execute(json!({"op":"preview_graph", "root":root.path(), "snapshot":doc}));
    let valid = preview(&doc)?;
    assert_eq!(valid["summary"]["tasks"], 1);
    assert_eq!(valid["summary"]["attachments"], 0);
    let mut corrupt = doc.clone();
    corrupt["value"][0]["tasks"][0]["attachments"][0]["contentBytes"] = json!("bad!");
    assert!(preview(&corrupt).is_err());
    doc["value"][0]["tasks"][0]["checklistItems"][0]["isChecked"] = Value::Null;
    assert!(preview(&doc).is_err());
    assert_eq!(store.snapshot()?, before);
    Ok(())
}

#[test]
fn malformed_optional_fields_cannot_silently_lose_data_on_import() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let path = root.join("input.json");
    for (key, invalid) in [
        ("importance", json!(["high"])),
        ("body", json!("a note")),
        ("body", json!({"content":["a note"]})),
        ("isReminderOn", json!("true")),
        ("hasAttachments", json!("true")),
        ("attachments", json!([null])),
        (
            "attachments",
            json!([
                {"id":"f","name":"original"},
                {"id":"f","name":"other","contentBytes":"AA=="}
            ]),
        ),
    ] {
        let mut doc: Value = serde_json::from_str(SAMPLE)?;
        let task = &mut doc["value"][0]["tasks"][0];
        if key == "hasAttachments" {
            task.as_object_mut().unwrap().remove("attachments");
        }
        task[key] = invalid;
        std::fs::write(&path, serde_json::to_vec(&doc)?)?;
        for request in [
            json!({"op":"preview_import","root":root,"path":path,"language":"en"}),
            json!({"op":"preview_graph","root":root,"snapshot":doc,"language":"en"}),
        ] {
            let err = execute(request).expect_err(key);
            assert!(err.to_string().is_ascii(), "{err}");
        }
    }
    let store = Store::open(root)?;
    assert_eq!(store.snapshot()?["pending"], 0);
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);
    let fixed = import(&store, &serde_json::from_str(SAMPLE)?)?;
    assert_eq!(fixed["summary"]["tasks"], 2);
    assert_eq!(fixed["summary"]["attachments"], 1);
    Ok(())
}

#[test]
fn shared_list_flags_are_checked_before_importing_their_tasks() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let path = root.join("list.json");
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    doc["value"][0]["isShared"] = json!("true");
    std::fs::write(&path, serde_json::to_vec(&doc)?)?;
    for request in [
        json!({"op":"preview_import","root":root,"path":path,"language":"en"}),
        json!({"op":"preview_graph","root":root,"snapshot":doc,"language":"en"}),
    ] {
        let err = execute(request).expect_err("isShared must be a boolean");
        assert_eq!(err.to_string(), "Unsupported field or value: isShared");
    }
    let store = Store::open(root)?;
    assert_eq!(store.snapshot()?["pending"], 0);
    doc["value"][0]["isShared"] = json!(true);
    let report = import(&store, &doc)?;
    assert_eq!(report["summary"]["warnings"]["共享清单按个人清单导入"], 1);
    assert_eq!(report["summary"]["tasks"], 2);
    Ok(())
}

#[test]
fn absent_graph_fields_and_metadata_only_files_still_allow_import() -> Result<()> {
    let home = tempdir()?;
    let store = Store::open(home.path())?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    let task = &mut doc["value"][0]["tasks"][0];
    task["body"] = json!({"content":null});
    task["isReminderOn"] = Value::Null;
    task["hasAttachments"] = Value::Null;
    task["attachments"] = json!([{"id":"f","name":"missing.txt","size":7}]);
    let report = import(&store, &doc)?;
    assert_eq!(report["summary"]["tasks"], 2);
    assert_eq!(report["summary"]["attachments"], 0);
    assert_eq!(report["summary"]["warnings"]["缺少文件内容，已跳过附件"], 1);
    Ok(())
}

#[test]
fn invalid_graph_attachment_metadata_never_creates_partial_tasks() -> Result<()> {
    let home = tempdir()?;
    let store = Store::open(home.path())?;
    for (key, bad) in [
        ("size", json!(-1)),
        ("size", json!("7")),
        ("contentBytes", json!([7])),
    ] {
        let mut doc: Value = serde_json::from_str(SAMPLE)?;
        doc["value"][0]["tasks"][0]["attachments"][0][key] = bad;
        assert!(import(&store, &doc).is_err());
    }
    assert_eq!(store.snapshot()?["pending"], 0);
    assert_eq!(std::fs::read_dir(home.path().join("files"))?.count(), 0);
    Ok(())
}

#[test]
fn an_out_of_range_graph_creation_date_uses_import_time_and_keeps_the_source() -> Result<()> {
    let home = tempdir()?;
    let mut store = Store::open(home.path())?;
    let mut doc: Value = serde_json::from_str(SAMPLE)?;
    let sentinel = "0001-01-01T00:00:00Z";
    doc["value"][0]["tasks"][0]["createdDateTime"] = json!(sentinel);
    import(&store, &doc)?;
    store.bind("local", uuid::Uuid::new_v4(), true)?;
    let event = &store.next_exchange()?.push[1];
    assert!(event.ms > 0);
    assert_eq!(
        event.changes["graph"]["source"]["createdDateTime"],
        sentinel
    );
    doc["value"][0]["tasks"][0]["title"] = Value::Null;
    assert!(import(&store, &doc).is_err());
    Ok(())
}

#[test]
fn preview_confirm_and_repeat_import_do_not_overwrite_local_edits() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let file = root.join("示例.json");
    std::fs::write(&file, SAMPLE)?;
    let preview = || execute(json!({"op":"preview_import","path":file,"root":root}));
    let confirm = |p: &Value| {
        execute(json!({"op":"confirm_import","path":file,"root":root,"proof":p["proof"]}))
    };
    let before = preview()?;
    let report = &before["summary"];
    assert_eq!(report["lists"], 1);
    assert_eq!(report["tasks"], 2);
    assert_eq!(report["completed"], 1);
    assert_eq!(report["steps"], 2);
    assert_eq!(report["attachments"], 1);
    assert!(report["warnings"].as_object().unwrap().is_empty());
    assert!(Store::open(root)?.state()?.tasks.is_empty());
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 0);
    std::fs::write(&file, SAMPLE.replace("报销", "其他"))?;
    assert!(confirm(&before).is_err());
    std::fs::write(&file, SAMPLE)?;
    assert_eq!(confirm(&before)?, before);
    let local = Store::open(root)?;
    let state = local.state()?;
    let completed = state
        .tasks
        .values()
        .find(|r| r.fields["done"] == true)
        .unwrap();
    assert_eq!(
        completed.completed_at,
        Some(chrono::DateTime::parse_from_rfc3339("2026-11-03T01:30:00Z")?.timestamp_millis())
    );
    let task = state
        .tasks
        .values()
        .find(|r| r.fields["star"] == true)
        .unwrap();
    assert_eq!(task.fields["due"], "2027-03-01");
    assert_eq!(task.fields["remind"], "2027-03-01T01:30:00+00:00");
    assert_eq!(task.fields["notes"], "发票与行程单一同提交。");
    assert_eq!(
        task.fields["list"],
        json!(state.lists.values().next().unwrap().id)
    );
    let (_, meta) = task
        .fields
        .iter()
        .find(|(k, _)| k.starts_with("file:"))
        .unwrap();
    assert_eq!(local.blob(meta["hash"].as_str().unwrap())?, b"Invoice");
    execute(
        json!({"op":"edit","kind":"task","id":task.id,"changes":{"title":"本地修改"},"root":root}),
    )?;
    let again = preview()?;
    assert_eq!(again["summary"]["skipped"], 3);
    assert_eq!(again["summary"]["tasks"], 0);
    let snapshot: Value = serde_json::from_str(SAMPLE)?;
    let graph = execute(json!({"op":"preview_graph","root":root,"snapshot":snapshot}))?;
    assert_eq!(graph["summary"], again["summary"]);
    confirm(&again)?;
    assert_eq!(local.snapshot()?["pending"], 4);
    assert_eq!(local.state()?.tasks[&task.id].fields["title"], "本地修改");
    assert_eq!(std::fs::read_dir(root.join("files"))?.count(), 1);
    Ok(())
}

#[test]
fn reject_partial_files_and_report_unsupported_values() -> Result<()> {
    let home = tempdir()?;
    let root = home.path();
    let file = root.join("sample.json");
    let preview = |text: &str| {
        std::fs::write(&file, text)?;
        execute(json!({"op":"preview_import","path":file,"root":root}))
    };
    assert!(preview(r#"{"value":[],"@odata.nextLink":"https://example.org/next"}"#).is_err());
    assert!(preview(&SAMPLE.replace("发票示例.txt", "../wrong.txt")).is_err());
    assert!(preview(&SAMPLE.replace("demo-002", "demo-001")).is_err());
    assert!(preview(&SAMPLE.replace("SW52b2ljZQ==", "INVALID")).is_err());
    let previewed = preview(&SAMPLE.replace("UTC", "Unknown Time Zone"))?;
    assert_eq!(
        previewed["summary"]["warnings"].as_object().unwrap().len(),
        2
    );
    assert!(Store::open(root)?.state()?.tasks.is_empty());
    Ok(())
}

#[test]
fn language_changes_diagnostics_only() -> Result<()> {
    let home = tempdir()?;
    let path = home.path().join("tasks.json");
    let mut doc: Value = serde_json::from_str(&SAMPLE.replace("UTC", "Unknown"))?;
    doc["value"][0]["isShared"] = json!(true);
    doc["value"][0]["displayName"] = json!("我的清单");
    std::fs::write(&path, serde_json::to_vec(&doc)?)?;
    let preview = |language: &str| {
        execute(json!({"op":"preview_import","root":home.path(),"path":path,"language":language}))
    };
    let zh = preview("zh-Hans")?;
    let en = preview("en-GB")?;
    assert_eq!(zh["proof"], en["proof"]);
    assert_eq!(zh["summary"]["warnings"]["共享列表按个人列表导入"], 1);
    assert_eq!(
        en["summary"]["warnings"]["A shared list was imported as a personal list."],
        1
    );
    assert_ne!(zh["summary"]["warnings"], en["summary"]["warnings"]);
    assert!(en["summary"]["warnings"].to_string().is_ascii());
    execute(
        json!({"op":"confirm_import","root":home.path(),"language":"en","path":path,"proof":zh["proof"]}),
    )?;
    let snapshot =
        |language: &str| execute(json!({"op":"snapshot","root":home.path(),"language":language}));
    assert_eq!(snapshot("en")?, snapshot("zh")?);
    assert_eq!(snapshot("zh")?["lists"][0]["fields"]["title"], "我的清单");
    std::fs::write(&path, include_str!("../../../samples/graph-todo.en.json"))?;
    let duplicate = preview("en")?;
    assert_eq!(duplicate["summary"]["skipped"], 3);
    assert_eq!(duplicate["summary"]["tasks"], 0);
    assert!(snapshot("en")?.to_string().contains("报销"));
    assert_eq!(
        execute(json!({"language":"en"})).unwrap_err().to_string(),
        "Missing parameter root"
    );
    assert_eq!(execute(json!({})).unwrap_err().to_string(), "缺少参数 root");
    Ok(())
}
