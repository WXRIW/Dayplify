use anyhow::Result;
use dayplify_core::{
    model::{Entity::Task, Event, Exchange, Fields, Workspace},
    store::Store,
};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn changes(value: Value) -> Fields {
    serde_json::from_value(value).unwrap()
}

fn exchange(device: &mut Store, server: &mut Store) -> Result<()> {
    let sent = device.next_exchange()?;
    device.acknowledge(&sent, server.exchange(&sent)?)
}

#[test]
fn renaming_and_completing_the_same_step_offline_preserves_both_edits() -> Result<()> {
    let dir = tempdir()?;
    let mut hub = Store::open(dir.path().join("server"))?;
    let mut a = Store::open(dir.path().join("a"))?;
    let mut b = Store::open(dir.path().join("b"))?;
    let key = format!("step:{}", Uuid::new_v4());
    let step = |title: &str, done: bool| json!({"title":title,"done":done,"created":42});
    let item = a.edit(
        Task,
        None,
        changes(json!({
            "title":"Invoice", (&key):step("Review",false)
        })),
    )?;
    for device in [&mut a, &mut b] {
        device.bind("local", hub.identity()?, true)?;
        exchange(device, &mut hub)?;
    }
    a.edit(
        Task,
        Some(item),
        changes(json!({(&key):step("Check totals",false)})),
    )?;
    b.edit(
        Task,
        Some(item),
        changes(json!({(&key):step("Review",true)})),
    )?;
    let stale = b.state()?.tasks[&item].heads.clone();
    for device in [&mut b, &mut a] {
        exchange(device, &mut hub)?;
    }
    exchange(&mut b, &mut hub)?;
    for device in [&a, &b, &hub] {
        let task = &device.state()?.tasks[&item];
        assert_eq!(task.fields[&key], step("Check totals", true));
        assert!(task.conflicts.is_empty());
    }
    // An editor that only saw B's change cannot replace the merged title.
    assert!(
        b.edit_observed(
            Task,
            Some(item),
            changes(json!({(&key):step("Review",false)})),
            Some(stale)
        )
        .is_err()
    );
    b.edit(
        Task,
        Some(item),
        changes(json!({(&key):step("Check totals",false)})),
    )?;
    exchange(&mut b, &mut hub)?;
    exchange(&mut a, &mut hub)?;
    assert_eq!(
        a.state()?.tasks[&item].fields[&key],
        step("Check totals", false)
    );
    Ok(())
}

#[test]
fn two_conflicting_edits_cannot_undo_a_third_devices_independent_work() -> Result<()> {
    let item = Uuid::new_v4();
    let step = format!("step:{}", Uuid::new_v4());
    let base = Event {
        kind: Task,
        item,
        ms: 1,
        id: Uuid::new_v4(),
        changes: changes(json!({(&step):{"title":"Review","done":false}, "notes":"a\nb\nc\n"})),
        parents: Default::default(),
    };
    let edits = [
        ("Totals", false, "A\nb\nc\n"),
        ("Review", true, "a\nB\nc\n"),
        ("Prices", false, "X\nb\nc\n"),
    ];
    // Vary the devices' clock order too, independently of upload order.
    for order in THREE_DEVICE_ORDERS {
        let mut state = Workspace::default();
        state.apply(base.clone())?;
        for (index, i) in order.into_iter().enumerate() {
            let (name, done, notes) = edits[i];
            state.apply(Event {
                kind: Task,
                item,
                ms: index as i64 + 2,
                id: Uuid::new_v4(),
                changes: changes(json!({ (&step): {"title":name,"done":done}, "notes":notes })),
                parents: [(step.clone(), base.id), ("notes".into(), base.id)].into(),
            })?;
        }
        let task = &state.tasks[&item];
        let mut renames = order.into_iter().filter(|&i| i != 1);
        let prior = edits[renames.next().unwrap()];
        let latest = edits[renames.next().unwrap()];
        assert_eq!(task.fields[&step], json!({"title":latest.0,"done":true}));
        assert_eq!(task.fields["notes"], latest.2.replace('b', "B"));
        assert_eq!(task.conflicts.len(), 2);
        assert!(
            task.conflicts
                .iter()
                .any(|c| c["field"] == step && c["value"]["title"] == prior.0)
        );
        let prior_notes = if order[2] == 1 {
            prior.2.to_owned()
        } else {
            prior.2.replace('b', "B")
        };
        assert!(
            task.conflicts
                .iter()
                .any(|c| c["field"] == "notes" && c["value"] == prior_notes)
        );
    }
    Ok(())
}

const THREE_DEVICE_ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

#[test]
fn late_offline_edit_cannot_erase_a_follow_up_to_an_automatic_merge() -> Result<()> {
    let dir = tempdir()?;
    let mut hub = Store::open(dir.path().join("hub"))?;
    let mut a = Store::open(dir.path().join("a"))?;
    let mut b = Store::open(dir.path().join("b"))?;
    let mut late = Store::open(dir.path().join("late"))?;
    let item = a.edit(
        Task,
        None,
        changes(json!({
            "title":"Review","notes":"a\n1\nb\n2\nc\n3\nd\n"
        })),
    )?;
    for device in [&mut a, &mut b, &mut late] {
        device.bind("local", hub.identity()?, true)?;
        exchange(device, &mut hub)?;
    }
    // The oldest offline edit arrives last. It changes the replay order
    // and hence the synthetic revision of A+B which the editor observed.
    late.edit(
        Task,
        Some(item),
        changes(json!({"notes":"a\n1\nb\n2\nC\n3\nd\n"})),
    )?;
    let late_op = late.next_exchange()?.push[0].clone();
    for (device, notes) in [
        (&mut a, "A\n1\nb\n2\nc\n3\nd\n"),
        (&mut b, "a\n1\nB\n2\nc\n3\nd\n"),
    ] {
        device.edit(Task, Some(item), changes(json!({"notes":notes})))?;
        let mut op = device.next_exchange()?.push.remove(0);
        // Give both devices a strictly later clock, even on coarse timers.
        op.ms = late_op.ms + 10;
        device.db.execute(
            "UPDATE events SET ms=?1, body=?2 WHERE id=?3",
            (op.ms, serde_json::to_string(&op)?, op.id.to_string()),
        )?;
        exchange(device, &mut hub)?;
    }
    let home = dir.path().join("editor");
    let mut editor = Store::open(&home)?;
    editor.bind("local", hub.identity()?, false)?;
    exchange(&mut editor, &mut hub)?;
    assert_eq!(
        editor.state()?.tasks[&item].fields["notes"],
        "A\n1\nB\n2\nc\n3\nd\n"
    );
    editor.edit(
        Task,
        Some(item),
        changes(json!({"notes":"A\n1\nB\n2\nc\n3\nD\n"})),
    )?;
    exchange(&mut editor, &mut hub)?;
    exchange(&mut late, &mut hub)?;
    drop(editor);
    let mut reopened = Store::open(&home)?;
    exchange(&mut reopened, &mut hub)?;
    exchange(&mut a, &mut hub)?;
    exchange(&mut b, &mut hub)?;
    for device in [&hub, &reopened, &late, &a, &b] {
        let task = &device.state()?.tasks[&item];
        assert_eq!(task.fields["notes"], "A\n1\nB\n2\nC\n3\nD\n");
        assert!(task.conflicts.is_empty());
        assert_eq!(device.snapshot()?["pending"], 0);
    }
    Ok(())
}

#[test]
fn editing_imported_notes_on_two_devices_does_not_conflict_on_line_endings() -> Result<()> {
    let dir = tempdir()?;
    let mut hub = Store::open(dir.path().join("hub"))?;
    let mut first = Store::open(dir.path().join("first"))?;
    let mut second = Store::open(dir.path().join("second"))?;
    let item = hub.edit(
        Task,
        None,
        changes(json!({"title":"Trip","notes":"train\r\nhotel\r\nmeal\r\n"})),
    )?;
    // Windows and web editors submit LF even if the source used CRLF.
    for (device, text) in [
        (&mut first, "TRAIN\nhotel\nmeal\n"),
        (&mut second, "train\nhotel\nMEAL\n"),
    ] {
        device.bind("local", hub.identity()?, false)?;
        exchange(device, &mut hub)?;
        device.edit(Task, Some(item), changes(json!({"notes":text})))?;
    }
    for device in [&mut first, &mut second] {
        exchange(device, &mut hub)?;
    }
    exchange(&mut first, &mut hub)?;
    for replica in [&first, &second, &hub] {
        let task = &replica.state()?.tasks[&item];
        assert_eq!(task.fields["notes"], "TRAIN\nhotel\nMEAL\n");
        assert!(task.conflicts.is_empty());
    }
    Ok(())
}

#[test]
fn simultaneous_edits_of_adjacent_note_lines_are_independent() -> Result<()> {
    let dir = tempdir()?;
    let mut hub = Store::open(dir.path().join("hub"))?;
    let mut devices = Vec::new();
    let item = hub.edit(
        Task,
        None,
        changes(json!({"title":"Review","notes":"a\nb\nc\n"})),
    )?;
    for (index, notes) in ["A\nb\nc\n", "a\nB\nc\n", "a\nb\nC\n"]
        .into_iter()
        .enumerate()
    {
        let mut d = Store::open(dir.path().join(index.to_string()))?;
        d.bind("local", hub.identity()?, false)?;
        exchange(&mut d, &mut hub)?;
        d.edit(Task, Some(item), changes(json!({"notes":notes})))?;
        devices.push(d);
    }
    for device in devices.iter_mut().rev() {
        exchange(device, &mut hub)?;
    }
    for device in &mut devices {
        exchange(device, &mut hub)?;
        let task = &device.state()?.tasks[&item];
        assert_eq!(task.fields["notes"], "A\nB\nC\n");
        assert!(task.conflicts.is_empty());
    }
    Ok(())
}

#[test]
fn same_millisecond_conflicts_survive_all_upload_orders_retries_and_undelete() -> Result<()> {
    let dir = tempdir()?;
    let item = Uuid::new_v4();
    let base = Event {
        item,
        kind: Task,
        id: Uuid::new_v4(),
        ms: 1000,
        changes: changes(json!({"title":"Original","notes":"original\n"})),
        parents: Default::default(),
    };
    let updates = ["first", "second", "third"].map(|title| Event {
        item,
        kind: Task,
        id: Uuid::new_v4(),
        ms: 1001,
        changes: changes(json!({"title":title,"notes":format!("{title}\n")})),
        parents: [("title".to_owned(), base.id), ("notes".to_owned(), base.id)].into(),
    });
    let mut updates = updates;
    updates[0].changes.insert("deleted".into(), json!(true));
    updates[1].changes.insert("done".into(), json!(true));
    updates[2].changes.insert("star".into(), json!(true));
    let mut reference = None;
    for (index, order) in THREE_DEVICE_ORDERS.into_iter().enumerate() {
        let path = dir.path().join(index.to_string());
        let mut hub = Store::open(&path)?;
        let mut request = Exchange {
            instance: hub.identity()?,
            generation: hub.generation()?,
            after: 0,
            push: vec![base.clone()],
        };
        hub.exchange(&request)?;
        for i in order {
            request.push = vec![updates[i].clone()];
            // Lose the acknowledgement, then retry across a process restart.
            hub.exchange(&request)?;
            drop(hub);
            hub = Store::open(&path)?;
            hub.exchange(&request)?;
        }
        request.push.clear();
        assert_eq!(hub.exchange(&request)?.events.len(), 4);
        let before = hub.snapshot()?["tasks"].clone();
        assert_eq!(&before, reference.get_or_insert(before.clone()));
        let task = &hub.state()?.tasks[&item];
        assert!(task.deleted_at.is_some());
        assert_eq!(task.conflicts.len(), 4);
        for op in &updates {
            for field in ["title", "notes"] {
                assert!(
                    task.fields[field] == op.changes[field]
                        || task.conflicts.iter().any(|c| c["field"] == field
                            && c["value"] == op.changes[field]
                            && c["version"] == json!(op.id))
                );
            }
        }
        hub.edit(Task, Some(item), changes(json!({"deleted":false})))?;
        let restored = &hub.state()?.tasks[&item];
        assert!(restored.deleted_at.is_none());
        assert_eq!(restored.fields["done"], true);
        assert_eq!(restored.fields["star"], true);
        assert_eq!(restored.conflicts, task.conflicts);
    }
    Ok(())
}
