use crate::list_icon::ListIcon;
use crate::model::*;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
    params_from_iter,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, SystemTime},
};
use uuid::Uuid;

pub struct Store {
    pub db: Connection,
    files: PathBuf,
}

#[derive(Debug)]
pub(crate) struct InvalidWorkspace(pub String);
impl std::fmt::Display for InvalidWorkspace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for InvalidWorkspace {}

#[derive(Debug)]
struct StaleEdit;
impl std::fmt::Display for StaleEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("此项在编辑时已更新。请先复制要保留的修改，重新打开后再试。")
    }
}
impl std::error::Error for StaleEdit {}

pub(crate) fn profile_key(url: &str, instance: Uuid) -> String {
    digest(format!("{url}\n{instance}").as_bytes())
}

// Derived for display only. Edits and sync always use the original title.
#[derive(serde::Serialize)]
pub struct ListSnapshot<'a> {
    #[serde(flatten)]
    record: &'a Record,
    #[serde(skip_serializing_if = "Option::is_none")]
    list_icon: Option<ListIcon<'a>>,
}

impl<'a> From<&'a Record> for ListSnapshot<'a> {
    fn from(record: &'a Record) -> Self {
        Self {
            record,
            list_icon: record
                .fields
                .get("title")
                .and_then(Value::as_str)
                .and_then(ListIcon::from_title),
        }
    }
}

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

// Snapshots are frequent and each bridge call opens a new Store. Remember
// successful checks for unchanged files, but always verify actual bytes at use.
#[derive(PartialEq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}
static VERIFIED: LazyLock<Mutex<HashMap<PathBuf, FileStamp>>> = LazyLock::new(Mutex::default);

fn read_blob(files: &Path, hash: &str) -> Result<Vec<u8>> {
    ensure!(valid_hash(hash), "无效的附件编号");
    let file = fs::File::open(files.join(hash))?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= MAX_FILE as u64,
        "附件校验失败"
    );
    let mut data = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut data)?;
    ensure!(
        data.len() <= MAX_FILE && digest(&data) == hash,
        "附件校验失败"
    );
    Ok(data)
}

fn available_blob(files: &Path, hash: &str, size: Option<u64>) -> bool {
    if !valid_hash(hash) {
        return false;
    }
    let path = files.join(hash);
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_FILE as u64 || size.is_some_and(|n| n != meta.len()) {
        return false;
    }
    let Ok(modified) = meta.modified() else {
        return read_blob(files, hash).is_ok();
    };
    let stamp = FileStamp {
        size: meta.len(),
        modified,
        created: meta.created().ok(),
    };
    if VERIFIED
        .lock()
        .is_ok_and(|cache| cache.get(&path) == Some(&stamp))
    {
        return true;
    }
    if read_blob(files, hash).is_err() {
        return false;
    }
    if let Ok(mut cache) = VERIFIED.lock() {
        if cache.len() >= 8192 {
            cache.clear();
        }
        cache.insert(path, stamp);
    }
    true
}

pub(crate) fn write_atomic(destination: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic_with(destination, |file| Ok(file.write_all(bytes)?))
}

pub(crate) fn write_atomic_with(
    destination: &Path,
    write: impl FnOnce(&mut fs::File) -> Result<()>,
) -> Result<()> {
    let name = destination.file_name().context("无效的保存路径")?;
    let directory = destination.parent().context("无效的保存路径")?;
    // tempfile passes paths directly to MoveFileExW. Use the existing parent's
    // extended-length path for both names, including a not-yet-created target.
    #[cfg(windows)]
    let directory = fs::canonicalize(if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    })?;
    let target = directory.join(name);
    let mut tmp = tempfile::NamedTempFile::new_in(directory)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    tmp.persist(target)?;
    Ok(())
}

fn setting(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0))
        .optional()?)
}
pub fn put_setting(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?1,?2)",
        [key, value],
    )?;
    Ok(())
}
fn replay(db: &Connection, id: Option<Uuid>) -> Result<Workspace> {
    let mut state = Workspace::default();
    // Keep per-item reads on the by_item index even for large workspaces.
    let mut query = db.prepare(if id.is_some() {
        "SELECT body FROM events WHERE item=?1 ORDER BY ms,id"
    } else {
        "SELECT body FROM events ORDER BY ms,id"
    })?;
    let mut rows = query.query(params_from_iter(id.map(|i| i.to_string())))?;
    while let Some(row) = rows.next()? {
        state.apply(serde_json::from_str(&row.get::<_, String>(0)?)?)?;
    }
    Ok(state)
}

// Chrono also accepts a space or lowercase separator and sub-nanosecond
// digits. Android and Apple cannot schedule all of those spellings. Adapt
// only the native snapshot, leaving the event log and edit bases untouched.
fn portable_reminder(text: &mut String) {
    if text.as_bytes().get(10) == Some(&b'T')
        && !text.ends_with('z')
        && !text
            .split_once('.')
            .is_some_and(|(_, rest)| rest.bytes().take_while(u8::is_ascii_digit).count() > 9)
    {
        return;
    }
    if let Ok(instant) = DateTime::parse_from_rfc3339(text) {
        *text = instant.to_rfc3339_opts(SecondsFormat::AutoSi, text.ends_with(['z', 'Z']));
    }
}

pub(crate) fn list_available(db: &Connection, id: Uuid) -> Result<bool> {
    Ok(replay(db, Some(id))?
        .lists
        .get(&id)
        .is_some_and(|record| record.deleted_at.is_none()))
}
pub(crate) fn insert(db: &Connection, event: &Event, synced: bool) -> Result<()> {
    event.validate()?;
    let id = event.id.to_string();
    let body = serde_json::to_string(event)?;
    let count = db.execute(
        "INSERT INTO events(id,item,ms,body,synced) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO NOTHING",
        params![&id, event.item.to_string(), event.ms, &body, synced],
    )?;
    if count == 0 {
        let prev: String =
            db.query_row("SELECT body FROM events WHERE id=?1", [&id], |r| r.get(0))?;
        ensure!(prev == body, "相同的操作标识包含不同数据");
    }
    Ok(())
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_workspace(path.as_ref(), None)
    }

    // Check the same connection that will perform the operation. Only login
    // may initialize an account directory. Older callers omit the selector.
    pub(crate) fn open_workspace(path: &Path, workspace: Option<&str>) -> Result<Self> {
        let files = path.join("files");
        let database = path.join("dayplify.db");
        let invalid = || InvalidWorkspace("无法打开当前资料库，请检查账号和本机数据。".into());
        let profile = workspace.filter(|name| *name != "Offline");
        let db = if let Some(key) = profile {
            ensure!(valid_hash(key) && database.is_file(), invalid());
            Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_WRITE)?
        } else {
            fs::create_dir_all(path)?;
            Connection::open(&database)?
        };
        db.busy_timeout(Duration::from_secs(6))?;
        // Never recreate only half a workspace. In particular, an empty
        // event table paired with an old cursor would skip the user's history.
        let tables: i64 = db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('meta','events')",
            [],
            |r| r.get(0),
        )?;
        ensure!(tables == 2 || (tables == 0 && profile.is_none()), invalid());
        if tables == 2 {
            ensure!(
                setting(&db, "identity")?.is_some_and(|s| Uuid::parse_str(&s).is_ok()),
                invalid()
            );
        }
        if let Some(key) = profile {
            let url = setting(&db, "server")?.ok_or_else(invalid)?;
            let instance = setting(&db, "instance")?
                .and_then(|s| Uuid::parse_str(&s).ok())
                .ok_or_else(invalid)?;
            ensure!(profile_key(&url, instance) == key, invalid());
        } else if tables == 2 && workspace == Some("Offline") {
            ensure!(
                setting(&db, "server")?.is_none() && setting(&db, "instance")?.is_none(),
                invalid()
            );
        }
        fs::create_dir_all(&files)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
        // Publish both tables and the identity together. Existing databases
        // need no write lock just to read a snapshot.
        let tx = db.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS events(
          seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
          item TEXT NOT NULL, ms INTEGER NOT NULL, body TEXT NOT NULL, synced INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS by_item ON events(item,ms,id);
        CREATE INDEX IF NOT EXISTS outbox ON events(synced,seq);
        CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);",
        )?;
        if tables == 0 {
            tx.execute(
                "INSERT OR IGNORE INTO meta(key,value) VALUES('identity',?1)",
                [Uuid::new_v4().to_string()],
            )?;
        }
        tx.commit()?;
        Ok(Self { db, files })
    }
    pub fn get(&self, k: &str) -> Result<Option<String>> {
        setting(&self.db, k)
    }
    pub fn identity(&self) -> Result<Uuid> {
        Ok(self.get("identity")?.context("无实例编号")?.parse()?)
    }
    pub fn generation(&self) -> Result<Uuid> {
        match self.get("generation")? {
            Some(g) => Ok(g.parse()?),
            None => self.identity(),
        }
    }
    pub fn state(&self) -> Result<Workspace> {
        let mut state = replay(&self.db, None)?;
        // One group tombstone ungroups even offline or concurrently moved lists.
        // Keep the original revision for subsequent edits and undo.
        for list in state.lists.values_mut() {
            if let Some(group) = list.fields.get_mut("group")
                && let Some(id) = group.as_str().and_then(|s| Uuid::parse_str(s).ok())
            {
                *group = match state.groups.get(&id) {
                    Some(record) if record.deleted_at.is_none() => json!(id),
                    _ => Value::Null,
                };
            }
        }
        Ok(state)
    }
    pub fn snapshot(&self) -> Result<Value> {
        // A background sync may commit between these reads. Keep the records
        // and their upload status on one SQLite snapshot, then release the
        // read transaction before checking potentially large files.
        let tx = self.db.unchecked_transaction()?;
        let mut state = self.state()?;
        let (pending, waiting): (i64, i64) = tx.query_row(
            "SELECT count(*), count(*) FILTER (WHERE synced=2) FROM events WHERE synced<>1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let server = setting(&tx, "server")?;
        let instance = setting(&tx, "instance")?;
        tx.commit()?;
        for task in state.tasks.values_mut() {
            if let Some(Value::String(text)) = task.fields.get_mut("remind") {
                portable_reminder(text);
            }
        }
        let cached: Vec<_> = state
            .tasks
            .values()
            .flat_map(|r| r.fields.iter())
            .filter(|(key, _)| key.starts_with("file:"))
            .filter_map(|(_, v)| {
                let hash = v["hash"].as_str()?;
                available_blob(&self.files, hash, v["size"].as_u64()).then_some(hash)
            })
            .collect();
        let lists = state
            .lists
            .values()
            .map(ListSnapshot::from)
            .collect::<Vec<_>>();
        Ok(json!({"tasks":state.tasks.values().collect::<Vec<_>>(),
            "groups":state.groups.values().collect::<Vec<_>>(),
            "lists":lists,"pending":pending,"cached":cached,
            "waiting":waiting,"server":server,"instance":instance}))
    }

    pub fn edit(&mut self, kind: Entity, id: Option<Uuid>, changes: Fields) -> Result<Uuid> {
        self.edit_observed(kind, id, changes, None)
    }
    pub fn edit_observed(
        &mut self,
        kind: Entity,
        id: Option<Uuid>,
        changes: Fields,
        expected: Option<std::collections::BTreeMap<String, Uuid>>,
    ) -> Result<Uuid> {
        self.commit_edit(kind, id, changes, expected, None, None)
            .map(|(item, _)| item)
    }
    /// Only the window that actually wrote this deletion can offer to undo it.
    /// Reading a snapshot after the write could pick up a later deletion instead.
    pub(crate) fn set_deleted(
        &mut self,
        kind: Entity,
        id: Uuid,
        deleted: bool,
        expected: std::collections::BTreeMap<String, Uuid>,
    ) -> Result<Option<Uuid>> {
        let changes = Fields::from([("deleted".into(), Value::Bool(deleted))]);
        match self.commit_edit(kind, Some(id), changes, Some(expected), None, None) {
            Ok((_, event)) => Ok(event),
            Err(e) if e.is::<StaleEdit>() => Ok(None),
            Err(e) => Err(e),
        }
    }
    /// The server's own edits are already in the authoritative event log.
    /// Use the same transactional revision checks without queuing an upload.
    pub fn edit_on_server(
        &mut self,
        kind: Entity,
        id: Option<Uuid>,
        changes: Fields,
        expected: std::collections::BTreeMap<String, Uuid>,
    ) -> Result<Uuid> {
        self.commit_edit(
            kind,
            id,
            changes,
            Some(expected),
            None,
            Some(Uuid::new_v4()),
        )
        .map(|(item, _)| item)
    }
    /// A browser can lose the response after the transaction commits. Use
    /// its creation request ID for deduplication in the account's own log.
    pub fn create_on_server(
        &mut self,
        kind: Entity,
        changes: Fields,
        request_id: Uuid,
    ) -> Result<Uuid> {
        self.commit_edit(kind, None, changes, None, None, Some(request_id))
            .map(|(item, _)| item)
    }
    fn commit_edit(
        &mut self,
        kind: Entity,
        id: Option<Uuid>,
        mut changes: Fields,
        expected: Option<std::collections::BTreeMap<String, Uuid>>,
        attachment: Option<(&str, &[u8])>,
        server_event: Option<Uuid>,
    ) -> Result<(Uuid, Option<Uuid>)> {
        // Keep the writer lock while saving an attachment via the same store.
        let tx = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        if id.is_none()
            && let Some(operation) = server_event
            && let Some(body) = tx
                .query_row(
                    "SELECT body FROM events WHERE id=?1",
                    [operation.to_string()],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
        {
            let previous: Event = serde_json::from_str(&body)?;
            ensure!(
                previous.kind == kind && previous.parents.is_empty() && previous.changes == changes,
                "相同的操作标识包含不同数据"
            );
            return Ok((previous.item, None));
        }
        let key = id.unwrap_or_else(Uuid::new_v4);
        let state = replay(&tx, Some(key))?;
        let current = state.get(&kind, &key);
        if id.is_some() {
            ensure!(current.is_some(), "项目不存在");
        }
        let mut parents = std::collections::BTreeMap::new();
        if let Some(record) = current {
            changes.retain(|k, v| record.fields.get(k) != Some(v));
            if changes.is_empty() {
                return Ok((key, None));
            }
            ensure!(
                record.deleted_at.is_none() || changes.get("deleted") == Some(&Value::Bool(false)),
                "项目已删除，请先恢复再编辑。"
            );
            for k in changes.keys() {
                if let Some(ref seen) = expected {
                    ensure!(seen.get(k) == record.heads.get(k), StaleEdit);
                }
                if let Some(prev) = record.heads.get(k) {
                    parents.insert(k.clone(), *prev);
                    if let Some(history) = record.history.get(k) {
                        history.describe(k, *prev, &mut parents);
                    }
                }
            }
        } else {
            ensure!(changes.contains_key("title"), "标题不能为空");
        }
        // A missing group never prevents renaming or restoring its former lists.
        if kind == Entity::List
            && let Some(group) = changes.get("group").and_then(Value::as_str)
        {
            let id = Uuid::parse_str(group).context("不支持的字段或内容格式：group")?;
            ensure!(
                replay(&tx, Some(id))?
                    .groups
                    .get(&id)
                    .is_some_and(|g| g.deleted_at.is_none()),
                "目标组不存在或已解散，请选择其他组。"
            );
        }
        // A list may have disappeared since the editor opened, even if the
        // edit does not move the task. Check under the same write lock.
        if kind == Entity::Task {
            let destination = changes
                .get("list")
                .or_else(|| current.and_then(|task| task.fields.get("list")));
            if let Some(list) = destination.and_then(Value::as_str)
                && list != "inbox"
                && let Ok(id) = Uuid::parse_str(list)
            {
                ensure!(
                    list_available(&tx, id)?,
                    "目标列表不存在或已删除，请先恢复列表或选择其他列表。"
                );
            }
        }
        // Preserve causal order even after a clock adjustment.
        let ms = Utc::now()
            .timestamp_millis()
            .max(current.map_or(0, |r| r.updated + 1));
        let op = Event {
            id: server_event.unwrap_or_else(Uuid::new_v4),
            item: key,
            kind,
            ms,
            changes,
            parents,
        };
        insert(&tx, &op, server_event.is_some())?;
        if let Some((hash, bytes)) = attachment {
            self.save_blob(hash, bytes)?;
        }
        tx.commit()?;
        Ok((key, Some(op.id)))
    }
    pub fn save_blob(&self, hash: &str, bytes: &[u8]) -> Result<()> {
        ensure!(
            valid_hash(hash) && bytes.len() <= MAX_FILE && digest(bytes) == hash,
            "附件校验失败"
        );
        let dst = self.files.join(hash);
        if dst.is_file() && self.blob(hash).is_ok() {
            return Ok(());
        }
        write_atomic(&dst, bytes)
    }
    pub fn blob(&self, hash: &str) -> Result<Vec<u8>> {
        read_blob(&self.files, hash)
    }
    pub fn attach(&mut self, task: Uuid, path: &Path) -> Result<String> {
        let file = fs::File::open(path).context("无法读取文件")?;
        let meta = file.metadata().context("无法读取文件")?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_FILE as u64,
            "当前版本支持不超过 25 MiB 的单个附件"
        );
        let mut data = Vec::with_capacity(meta.len() as usize);
        file.take(MAX_FILE as u64 + 1)
            .read_to_end(&mut data)
            .context("无法读取文件")?;
        ensure!(
            data.len() <= MAX_FILE,
            "当前版本支持不超过 25 MiB 的单个附件"
        );
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .context("无效的文件名")?;
        let hash = digest(&data);
        let key = format!("file:{}", Uuid::new_v4());
        self.commit_edit(
            Entity::Task,
            Some(task),
            Fields::from([(key, json!({"name":name,"size":data.len(),"hash":hash}))]),
            None,
            Some((&hash, &data)),
            None,
        )?;
        Ok(hash)
    }
    // Binding is explicit: never send an existing profile to a different instance.
    pub fn bind(&mut self, server: &str, instance: Uuid, merge: bool) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = instance.to_string();
        if let Some(old) = setting(&tx, "instance")? {
            ensure!(
                old == id && setting(&tx, "server")?.as_deref() == Some(server),
                "此资料库已关联另一台服务器"
            );
        } else {
            let has_data: bool =
                tx.query_row("SELECT EXISTS(SELECT 1 FROM events)", [], |r| r.get(0))?;
            ensure!(!has_data || merge, "本机有数据，合并前需要确认");
            put_setting(&tx, "instance", &id)?;
            put_setting(&tx, "generation", &id)?;
            put_setting(&tx, "server", server)?;
            put_setting(&tx, "cursor", "0")?;
        }
        tx.commit()?;
        Ok(())
    }
    /// On restore, re-read the backup before replaying acknowledged operations.
    /// 0 = ready to upload, 1 = confirmed, 2 = needs reconciliation or a missing blob.
    pub fn reconcile(&mut self, generation: Uuid) -> Result<bool> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let next = generation.to_string();
        if setting(&tx, "generation")? == Some(next.clone()) {
            return Ok(false);
        }
        ensure!(setting(&tx, "instance")?.is_some(), "未连接");
        tx.execute("UPDATE events SET synced=2 WHERE synced=1", [])?;
        put_setting(&tx, "generation", &next)?;
        put_setting(&tx, "cursor", "0")?;
        tx.commit()?;
        Ok(true)
    }
    pub fn waiting(&self) -> Result<i64> {
        Ok(self
            .db
            .query_row("SELECT count(*) FROM events WHERE synced=2", [], |r| {
                r.get(0)
            })?)
    }
    pub(crate) fn wait_for_blob(&self, event: Uuid, hash: &str) -> Result<()> {
        if let Ok(mut cache) = VERIFIED.lock() {
            cache.remove(&self.files.join(hash));
        }
        self.db.execute(
            "UPDATE events SET synced=2 WHERE id=?1 AND synced=0",
            [event.to_string()],
        )?;
        Ok(())
    }
    pub fn next_exchange(&self) -> Result<Exchange> {
        // Read the outbox and its cursor from the same generation, even when
        // a second client process is reconciling this profile.
        let tx = self.db.unchecked_transaction()?;
        // A Graph creation can contain files. Until that event is restored,
        // sending a later edit alone would create an incomplete record on peers.
        // Independent imports share an item ID. Let another complete creation
        // through, then release its edits once any creation is confirmed.
        let mut q = tx.prepare(
            "SELECT body FROM events AS pending WHERE synced=0 AND (
                NOT EXISTS (
                    SELECT 1 FROM events AS waiting INDEXED BY by_item
                    WHERE waiting.item=pending.item AND waiting.synced=2
                        AND json_type(waiting.body,'$.changes.title')='text'
                        AND json_type(waiting.body,'$.parents.title') IS NULL
                ) OR (
                    json_type(body,'$.changes.title')='text'
                    AND json_type(body,'$.parents.title') IS NULL
                ) OR EXISTS (
                    SELECT 1 FROM events AS confirmed INDEXED BY by_item
                    WHERE confirmed.item=pending.item AND confirmed.synced=1
                        AND json_type(confirmed.body,'$.changes.title')='text'
                        AND json_type(confirmed.body,'$.parents.title') IS NULL
                )
             ) ORDER BY seq LIMIT ?1",
        )?;
        let rows = q.query_map([BATCH], |r| r.get::<_, String>(0))?;
        let mut push = Vec::new();
        for row in rows {
            push.push(serde_json::from_str(&row?)?);
        }
        Ok(Exchange {
            instance: self.get("instance")?.context("未连接")?.parse()?,
            generation: self.generation()?,
            after: self.get("cursor")?.context("同步进度不可用")?.parse()?,
            push,
        })
    }

    pub fn exchange(&mut self, request: &Exchange) -> Result<Page> {
        let instance = self.identity()?;
        ensure!(
            request.instance == instance
                && request.generation == self.generation()?
                && request.push.len() <= BATCH
                && request.after >= 0,
            "同步请求与实例不匹配"
        );
        for event in &request.push {
            event.validate()?;
            for (hash, size) in event.blobs() {
                ensure!(available_blob(&self.files, hash, size), "附件尚未上传");
            }
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let high: i64 =
            tx.query_row("SELECT coalesce(max(seq),0) FROM events", [], |r| r.get(0))?;
        ensure!(request.after <= high, "服务器历史已回退，请先核对备份");
        for op in &request.push {
            insert(&tx, op, true)?;
        }
        let mut cursor = request.after;
        let mut events = Vec::new();
        {
            let mut q =
                tx.prepare("SELECT seq,body FROM events WHERE seq>?1 ORDER BY seq LIMIT ?2")?;
            let mut rows = q.query(params![cursor, BATCH])?;
            while let Some(row) = rows.next()? {
                cursor = row.get(0)?;
                events.push(serde_json::from_str(&row.get::<_, String>(1)?)?);
            }
        }
        tx.commit()?;
        Ok(Page {
            instance,
            generation: request.generation,
            cursor,
            more: events.len() == BATCH,
            events,
            accepted: Some(request.push.iter().map(|event| event.id).collect()),
        })
    }

    pub fn acknowledge(&mut self, sent: &Exchange, page: Page) -> Result<()> {
        page.validate_for(sent)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            setting(&tx, "cursor")? == Some(sent.after.to_string())
                && setting(&tx, "instance")? == Some(sent.instance.to_string())
                && setting(&tx, "generation")? == Some(sent.generation.to_string()),
            "另一个同步已经完成，请重试"
        );
        for event in page.events {
            insert(&tx, &event, true)?;
            tx.execute(
                "UPDATE events SET synced=1 WHERE id=?1 AND synced<>1",
                [event.id.to_string()],
            )?;
        }
        for event in &sent.push {
            tx.execute(
                "UPDATE events SET synced=1 WHERE id=?1",
                [event.id.to_string()],
            )?;
        }
        put_setting(&tx, "cursor", &page.cursor.to_string())?;
        if !page.more {
            // Recheck after every completed pull. A waiting attachment may have
            // been downloaded or reattached since the initial recovery pass.
            let mut ready = Vec::new();
            {
                let mut q = tx.prepare("SELECT body FROM events WHERE synced=2")?;
                let rows = q.query_map([], |r| r.get::<_, String>(0))?;
                for row in rows {
                    let event: Event = serde_json::from_str(&row?)?;
                    if event
                        .blobs()
                        .all(|(hash, size)| available_blob(&self.files, hash, size))
                    {
                        ready.push(event.id.to_string());
                    }
                }
            }
            for id in ready {
                tx.execute("UPDATE events SET synced=0 WHERE id=?1", [id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
