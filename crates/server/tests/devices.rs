mod common;

use anyhow::Result;
use dayplify_core::{
    bridge::execute,
    model::Entity::Task,
    store::{Store, digest},
    sync::{Remote, authenticate},
};
use dayplify_server::{app, backup};
use serde_json::json;
use std::{collections::BTreeSet, fs, path::Path, sync::Barrier, thread};
use tempfile::tempdir;
use uuid::Uuid;

fn log(store: &Store) -> Result<BTreeSet<String>> {
    Ok(store
        .db
        .prepare("SELECT body FROM events")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn push(client: &mut Store, hub: &mut Store, drop_reply: bool) -> Result<()> {
    let batch = client.next_exchange()?;
    for hash in batch.push.iter().flat_map(|event| event.files()) {
        hub.save_blob(hash, &client.blob(hash)?)?;
    }
    let page = hub.exchange(&batch)?;
    if !drop_reply {
        client.acknowledge(&batch, page)?;
    }
    Ok(())
}

#[test]
fn concurrent_recovery_after_account_switches_with_identical_task_ids() -> Result<()> {
    const DEVICES: usize = 3;
    const ROUNDS: usize = 12;
    let root = tempdir()?;
    let live = root.path().join("live");
    let archive = root.path().join("backup");
    let restored = root.path().join("restored");
    let (running, first) = common::provision(&live)?;
    let second = running.sign_in(root.path(), "register", "second")?;
    drop(running);
    let runtime = tokio::runtime::Runtime::new()?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let url = format!("http://{}", listener.local_addr()?);
    let accounts = [first, second];
    let ids = accounts
        .each_ref()
        .map(|a| a["account_id"].as_str().unwrap());
    let names = accounts.each_ref().map(|a| a["username"].as_str().unwrap());
    let profiles = ids.map(|id| digest(format!("{url}\n{id}").as_bytes()));
    let device = |i: usize| root.path().join(format!("device-{i}"));
    let home = |i: usize, n: usize| device(i).join(&profiles[n]);
    let workspace = |dir: &Path, n: usize| dir.join("users").join(ids[n]);
    let mut tasks = vec![];
    for n in 0..2 {
        let mut hub = Store::open(workspace(&live, n))?;
        for i in 0..DEVICES {
            let path = home(i, n);
            let mut local = Store::open(&path)?;
            local.bind(&url, hub.identity()?, false)?;
            if i == 0 {
                // Identical Graph IDs deliberately produce the same list and
                // task IDs in both accounts. Only the workspace distinguishes them.
                let doc = json!({"value":[{"id":"l","displayName":names[n],"tasks":[{
                    "id":"t","title":"Original","status":"notStarted",
                    "body":{"content":"a\nb\nc\n"}
                }]}]});
                let mut request = json!({"root":path,"workspace":profiles[n],"op":"preview_graph","snapshot":doc});
                let report = execute(request.clone())?;
                request["proof"] = report["proof"].clone();
                request["op"] = json!("confirm_graph");
                execute(request)?;
                tasks.push(*local.state()?.tasks.keys().next().unwrap());
            }
            push(&mut local, &mut hub, false)?;
        }
    }
    assert_eq!(tasks[0], tasks[1]);
    let item = tasks[0];
    backup::create(&live, &archive)?;
    let mut files = [Vec::new(), Vec::new()];
    for n in 0..2 {
        let mut hub = Store::open(workspace(&live, n))?;
        // Only the devices will have this acknowledged post-backup change.
        let mut origin = Store::open(home(0, n))?;
        origin.edit(
            Task,
            Some(item),
            serde_json::from_value(json!({"star":true}))?,
        )?;
        push(&mut origin, &mut hub, false)?;
        for i in 1..DEVICES {
            push(&mut Store::open(home(i, n))?, &mut hub, false)?;
        }
    }

    // Reopen the selected account on every switch. Stale callbacks holding
    // the other profile must fail even though the task ID is valid there.
    for i in 0..DEVICES {
        for round in 0..ROUNDS {
            for n in 0..2 {
                let mut req = json!({"root":home(i,n),"workspace":profiles[1-n],
                    "op":"edit","kind":"task","id":item,"changes":{"title":"wrong account"}});
                assert!(execute(req.clone()).is_err());
                req["workspace"] = json!(profiles[n]);
                if round == 0 {
                    let notes = ["A\nb\nc\n", "a\nB\nc\n", "a\nb\nC\n"][i];
                    req["changes"] = json!({"title":format!("{}-{i}", names[n]), "notes":notes});
                    execute(req.clone())?;
                    let file = device(i).join("same-name.txt");
                    fs::write(&file, format!("{}-{i}", names[n]))?;
                    files[n].push(Store::open(home(i, n))?.attach(item, &file)?);
                }
                let step = format!("step:{}", Uuid::new_v4());
                req["changes"] =
                    json!({(step):{"title":format!("{}-{i}-{round}",names[n]),"done":false}});
                execute(req)?;
            }
        }
    }
    let mut expected = [BTreeSet::new(), BTreeSet::new()];
    for (n, expected_log) in expected.iter_mut().enumerate() {
        for i in 0..DEVICES {
            expected_log.extend(log(&Store::open(home(i, n))?)?);
        }
        assert_eq!(expected_log.len(), 3 + DEVICES * (ROUNDS + 2));
        let mut local = Store::open(home(0, n))?;
        push(&mut local, &mut Store::open(workspace(&live, n))?, true)?;
        assert!(local.snapshot()?["pending"].as_u64().unwrap() > 0);
    }
    backup::restore(&archive, &restored)?;
    let router = app(&restored)?;
    let handle = runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut clients = Vec::new();
    for i in 0..DEVICES {
        let mut pair = Vec::new();
        for n in 0..2 {
            let login = authenticate(&device(i), &url, names[n], "temporary-test-password", false)?;
            assert_eq!(login["profile"], profiles[n]);
            let remote = Remote::new(&url, login["token"].as_str().unwrap())?;
            let mut wrong = Store::open(home(i, 1 - n))?;
            let before = wrong.snapshot()?;
            assert!(remote.sync(&mut wrong).is_err());
            assert_eq!(wrong.snapshot()?, before);
            pair.push((remote, Store::open(home(i, n))?));
        }
        clients.push(pair);
    }
    // All three devices reconnect together. No network ordering is assumed.
    let ready = Barrier::new(DEVICES);
    thread::scope(|scope| -> Result<()> {
        let mut jobs = vec![];
        for pair in &mut clients {
            jobs.push(scope.spawn(|| -> Result<()> {
                ready.wait();
                for (remote, local) in pair {
                    assert_eq!(remote.sync(local)?["restored"], true);
                }
                Ok(())
            }));
        }
        for job in jobs {
            job.join().unwrap()?;
        }
        Ok(())
    })?;
    for n in 0..2 {
        let hub = Store::open(workspace(&restored, n))?;
        assert_eq!(log(&hub)?, expected[n]);
        let state = hub.state()?;
        assert_eq!(state.tasks.len(), 1);
        let task = &state.tasks[&item];
        assert_eq!(task.fields["notes"], "A\nB\nC\n");
        assert_eq!(task.fields["star"], true);
        assert_eq!(
            task.fields
                .keys()
                .filter(|k| k.starts_with("step:"))
                .count(),
            DEVICES * ROUNDS
        );
        let mut titles: BTreeSet<_> = task
            .conflicts
            .iter()
            .filter(|c| c["field"] == "title")
            .map(|c| c["value"].as_str().unwrap().to_owned())
            .collect();
        titles.insert(task.fields["title"].as_str().unwrap().to_owned());
        assert_eq!(
            titles,
            (0..DEVICES).map(|i| format!("{}-{i}", names[n])).collect()
        );
        for pair in &mut clients {
            let (remote, local) = &mut pair[n];
            remote.sync(local)?;
            assert_eq!(remote.sync(local)?["sent"], 0);
            assert_eq!(local.snapshot()?["pending"], 0);
            assert_eq!(log(local)?, expected[n]);
            assert_eq!(local.snapshot()?["tasks"], hub.snapshot()?["tasks"]);
            for (i, hash) in files[n].iter().enumerate() {
                remote.download(local, hash)?;
                assert_eq!(local.blob(hash)?, format!("{}-{i}", names[n]).as_bytes());
                assert!(remote.download(local, &files[1 - n][i]).is_err());
                assert!(local.blob(&files[1 - n][i]).is_err());
            }
        }
    }
    handle.abort();
    let _ = runtime.block_on(handle);
    Ok(())
}
