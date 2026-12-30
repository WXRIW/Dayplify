//! Interactive Microsoft To Do import for native system browsers. Only the
//! authorization URL, list summaries and import receipts cross the UI bridge.
//! Only an explicit export writes the selected snapshot to a user file.
//! The verifier and bearer token stay in memory.
mod auth;
mod graph;

use crate::{bridge::open_workspace, migration::import_graph_snapshot};
use anyhow::{Context, Result, anyhow, bail, ensure};
use auth::Login;
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use uuid::Uuid;

const EXPIRED: &str = "Microsoft 登录已过期，请重新登录";
const SIGN_IN: &str = "无法完成 Microsoft 登录，请重试";
const INVALID: &str = "Microsoft 登录回调无效，请重新登录";
const CANCELLED: &str = "已取消 Microsoft To Do 导入";
const BUSY: &str = "Microsoft To Do 导入正在进行中";
const SELECT: &str = "请重新选择要导入的列表";
const PREVIEW: &str = "请先预览 Microsoft To Do 数据";

fn http_client() -> Result<Client> {
    Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| anyhow!(SIGN_IN))
}

struct Account {
    token: String,
    expires: Instant,
    lists: Vec<Value>,
    preview: Option<Preview>,
}

struct Preview {
    snapshot: Value,
    proof: String,
}

impl Account {
    fn selected(&self, ids: &Value) -> Result<Vec<Value>> {
        let ids = ids.as_array().context(SELECT)?;
        ensure!(!ids.is_empty() && ids.len() <= self.lists.len(), SELECT);
        let keys: HashSet<_> = ids.iter().filter_map(Value::as_str).collect();
        ensure!(keys.len() == ids.len(), SELECT);
        let lists: Vec<_> = self
            .lists
            .iter()
            .filter(|l| l["id"].as_str().is_some_and(|s| keys.contains(s)))
            .cloned()
            .collect();
        ensure!(lists.len() == keys.len(), SELECT);
        Ok(lists)
    }
}

enum Phase {
    Login(Login),
    Ready(Account),
    Closed,
}

struct Session {
    root: PathBuf,
    created: Instant,
    cancelled: AtomicBool,
    phase: Mutex<Phase>,
}

impl Session {
    fn check(&self) -> Result<()> {
        ensure!(!self.cancelled.load(Ordering::Relaxed), CANCELLED);
        ensure!(self.created.elapsed() < Duration::from_secs(3600), EXPIRED);
        Ok(())
    }

    fn apply(&self, req: &Value) -> Result<Value> {
        let mut phase = self.phase.try_lock().map_err(|_| anyhow!(BUSY))?;
        self.check()?;
        if req["op"] == "ms_todo_lists" {
            ensure!(matches!(*phase, Phase::Login(_)), EXPIRED);
            let Phase::Login(login) = std::mem::replace(&mut *phase, Phase::Closed) else {
                unreachable!()
            };
            let client = http_client()?;
            let access = login.exchange(&client, req["callback"].as_str().context(INVALID)?)?;
            let expires = Instant::now() + Duration::from_secs(access.expires_in.min(3600));
            self.check()?;
            let lists = graph::lists(&client, &access.access_token, &self.cancelled)?;
            self.check()?;
            let rows: Vec<_> = lists
                .iter()
                .map(|list| {
                    json!({
                        "id": list["id"], "name": list["displayName"], "shared": list["isShared"] == true
                    })
                })
                .collect();
            *phase = Phase::Ready(Account {
                token: access.access_token,
                expires,
                lists,
                preview: None,
            });
            return Ok(json!({"lists":rows}));
        }

        let Phase::Ready(account) = &mut *phase else {
            bail!(EXPIRED)
        };
        match req["op"].as_str() {
            Some("ms_todo_preview") => {
                account.preview = None;
                ensure!(Instant::now() < account.expires, EXPIRED);
                let lists = account.selected(&req["ids"])?;
                let snapshot = graph::snapshot(
                    &http_client()?,
                    &account.token,
                    &lists,
                    req["attachments"] == true,
                    &self.cancelled,
                )?;
                self.check()?;
                let summary =
                    import_graph_snapshot(&mut open_workspace(&self.root, req)?, &snapshot, None)?;
                self.check()?;
                account.preview = Some(Preview {
                    snapshot,
                    proof: summary["proof"].as_str().context(PREVIEW)?.to_owned(),
                });
                Ok(summary)
            }
            Some("ms_todo_export") => {
                let preview = account.preview.as_ref().context(PREVIEW)?;
                ensure!(req["proof"] == preview.proof, PREVIEW);
                let path = Path::new(req["path"].as_str().context("无效的保存路径")?);
                crate::migration::export_graph_snapshot(&preview.snapshot, path)
            }
            Some("ms_todo_confirm") => {
                let proof = req["proof"].as_str().context(PREVIEW)?;
                let snapshot = &account.preview.as_ref().context(PREVIEW)?.snapshot;
                let mut store = open_workspace(&self.root, req)?;
                self.check()?;
                let summary = import_graph_snapshot(&mut store, snapshot, Some(proof))?;
                *phase = Phase::Closed;
                Ok(summary)
            }
            _ => bail!(INVALID),
        }
    }
}

// The registry is never held over a network or database call. Cancel can drop
// a session while its worker is waiting for a response on a different thread.
static SESSIONS: LazyLock<Mutex<HashMap<String, Arc<Session>>>> = LazyLock::new(Mutex::default);

pub(crate) fn run(root: &Path, req: &Value) -> Result<Value> {
    let mut sessions = SESSIONS.lock().map_err(|_| anyhow!(BUSY))?;
    sessions.retain(|_, session| session.check().is_ok());
    if req["op"] == "ms_todo_start" {
        let login = Login::new()?;
        let url = login.url();
        let id = Uuid::new_v4().to_string();
        // A restarted view may have lost its handle to a previous sign-in.
        sessions.retain(|_, s| {
            if s.root != root {
                return true;
            }
            s.cancelled.store(true, Ordering::Relaxed);
            false
        });
        ensure!(sessions.len() < 4, BUSY);
        sessions.insert(
            id.clone(),
            Arc::new(Session {
                root: root.to_owned(),
                created: Instant::now(),
                cancelled: AtomicBool::new(false),
                phase: Mutex::new(Phase::Login(login)),
            }),
        );
        return Ok(json!({"session":id, "url":url.as_str()}));
    }
    let id = req["session"].as_str().context(EXPIRED)?;
    let session = sessions.get(id).filter(|s| s.root == root).cloned();
    if req["op"] == "ms_todo_cancel" {
        if let Some(session) = session {
            session.cancelled.store(true, Ordering::Relaxed);
            sessions.remove(id);
        }
        return Ok(json!(true));
    }
    let session = session.context(EXPIRED)?;
    drop(sessions);
    let result = session.apply(req);
    if session
        .phase
        .try_lock()
        .is_ok_and(|phase| matches!(*phase, Phase::Closed))
    {
        SESSIONS.lock().map_err(|_| anyhow!(BUSY))?.remove(id);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bridge::execute, store::Store};
    use tempfile::tempdir;

    #[test]
    fn cancellation_is_idempotent_bound_to_profile_and_nonblocking() -> Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        let start = execute(json!({"op":"ms_todo_start","root":root}))?;
        let id = start["session"].as_str().unwrap();
        let session = SESSIONS.lock().unwrap()[id].clone();
        let _in_use = session.phase.lock().unwrap();
        let mut cancel = json!({"op":"ms_todo_cancel","session":id,"root":root.join("other")});
        execute(cancel.clone())?;
        assert!(session.check().is_ok());
        cancel["root"] = json!(root);
        execute(cancel.clone())?;
        execute(cancel)?;
        assert!(session.check().is_err());
        assert!(execute(json!({"op":"ms_todo_lists","session":id,"root":root})).is_err());
        assert_eq!(std::fs::read_dir(root)?.count(), 0);
        Ok(())
    }

    #[test]
    fn direct_import_confirms_only_the_preview_and_deduplicates() -> Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        let data: Value =
            serde_json::from_str(include_str!("../../../../samples/graph-todo.json"))?;
        let mut store = Store::open(root)?;
        let before = import_graph_snapshot(&mut store, &data, None)?;
        let start = execute(json!({"op":"ms_todo_start","root":root}))?;
        let id = start["session"].as_str().unwrap();
        let account = Account {
            token: "private".into(),
            expires: Instant::now() + Duration::from_secs(30),
            lists: vec![json!({"id":"one"}), json!({"id":"two"})],
            preview: Some(Preview {
                snapshot: data.clone(),
                proof: before["proof"].as_str().unwrap().to_owned(),
            }),
        };
        for ids in [
            json!([]),
            json!(["unknown"]),
            json!(["one", "one"]),
            json!([123]),
        ] {
            assert!(account.selected(&ids).is_err());
        }
        assert_eq!(
            account.selected(&json!(["two"]))?,
            vec![json!({"id":"two"})]
        );
        let session = SESSIONS.lock().unwrap()[id].clone();
        *session.phase.lock().unwrap() = Phase::Ready(account);
        let destination = root.join("To Do 中文.json");
        let mut export = json!({"op":"ms_todo_export","root":root,"session":id,
            "path":destination,"proof":"wrong"});
        assert!(execute(export.clone()).is_err());
        assert!(!destination.exists());
        export["proof"] = before["proof"].clone();
        let mut failed = export.clone();
        failed["path"] = json!(root.join("missing").join("tasks.json"));
        assert!(execute(failed).is_err());
        assert_eq!(execute(export.clone())?, true);
        let saved = std::fs::read(&destination)?;
        assert_eq!(serde_json::from_slice::<Value>(&saved)?, data);
        let file = json!({"op":"preview_import","root":root,"path":destination});
        assert_eq!(execute(file.clone())?, before);
        // The Windows bridge must only persist the snapshot, even if the
        // request contains a workspace, a proof, or a login token.
        let mut desktop = json!({"op":"export_graph","root":root,"path":destination,
            "snapshot":data,"proof":"private","token":"private"});
        assert_eq!(execute(desktop.clone())?, true);
        assert_eq!(std::fs::read(&destination)?, saved);
        desktop["snapshot"]["@odata.nextLink"] = json!("more");
        assert!(execute(desktop).is_err());
        assert_eq!(std::fs::read(&destination)?, saved);
        let mut confirm = json!({"op":"ms_todo_confirm","root":root,"session":id,"proof":"wrong"});
        assert!(execute(confirm.clone()).is_err());
        assert_eq!(before, import_graph_snapshot(&mut store, &data, None)?);
        confirm["proof"] = before["proof"].clone();
        assert_eq!(execute(confirm.clone())?, before);
        assert!(execute(confirm).is_err());
        assert!(execute(export).is_err());
        let duplicate = execute(file)?;
        assert_eq!(duplicate["summary"]["tasks"], 0);
        assert_eq!(duplicate["summary"]["skipped"], 3);
        let after = import_graph_snapshot(&mut store, &data, None)?;
        assert_eq!(after["summary"]["tasks"], 0);
        assert_eq!(after["summary"]["lists"], 0);
        Ok(())
    }
}
