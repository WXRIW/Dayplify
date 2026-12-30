//! Import a local, expanded snapshot of Microsoft Graph To Do objects.
//! This module never contacts Graph or resolves any URL inside the input.
use crate::{
    model::{Entity, Event, Fields, MAX_EVENT, MAX_FILE},
    store::{Store, digest, insert, list_available},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Datelike, Timelike, Utc};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::{self, Read, Write},
    path::Path,
};
use time_tz::{OffsetResult, PrimitiveDateTimeExt};
use uuid::Uuid;

const MAX_INPUT: u64 = 64 * 1024 * 1024;

#[derive(Default, Serialize)]
struct Summary {
    lists: usize,
    tasks: usize,
    completed: usize,
    steps: usize,
    attachments: usize,
    skipped: usize,
    backfilled: usize,
    warnings: BTreeMap<String, usize>,
}
impl Summary {
    fn warn(&mut self, reason: &str) {
        *self.warnings.entry(reason.to_string()).or_default() += 1;
    }
}

fn required<'a>(item: &'a Value, key: &str) -> Result<&'a str> {
    item[key]
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .with_context(|| format!("缺少必填字段 {key}"))
}
// Check nested collections even for tasks that will be skipped as duplicates.
fn has_next_page(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.iter().any(|(key, child)| {
            (key.ends_with("@odata.nextLink") && !child.is_null()) || has_next_page(child)
        }),
        Value::Array(items) => items.iter().any(has_next_page),
        _ => false,
    }
}
fn children<'a>(object: &'a Value, key: &str, required: bool) -> Result<&'a [Value]> {
    if object[key].is_null() && !required {
        return Ok(&[]);
    }
    object[key]
        .as_array()
        .map(Vec::as_slice)
        .with_context(|| format!("需要数组字段 {key}"))
}
// Namespaced IDs let repeated imports find the same objects even after a rename
// or a deletion. Titles are deliberately excluded from identification.
fn source_id(parent: Uuid, kind: &str, entry: &Value) -> Result<Uuid> {
    let mut hash = Sha256::new();
    hash.update(b"dayplify:graph:v1");
    hash.update(parent.as_bytes());
    hash.update(kind);
    hash.update(required(entry, "id")?);
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    bytes[6] = (bytes[6] & 15) | 0x80;
    bytes[8] = (bytes[8] & 63) | 0x80;
    Ok(Uuid::from_bytes(bytes))
}
// Keep the original wall time in the source document. Never guess the
// device's time zone or choose between two possible DST offsets.
fn graph_instant(value: &Value) -> Option<DateTime<Utc>> {
    let raw = value["dateTime"].as_str()?;
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.to_utc());
    }
    let local: chrono::NaiveDateTime = raw.parse().ok()?;
    let zone = time_tz::timezones::get_by_name(value["timeZone"].as_str()?)?;
    let date = time::Date::from_calendar_date(
        local.year(),
        (local.month() as u8).try_into().ok()?,
        local.day() as u8,
    )
    .ok()?;
    let wall = date
        .with_hms_nano(
            local.hour() as u8,
            local.minute() as u8,
            local.second() as u8,
            local.nanosecond(),
        )
        .ok()?;
    let OffsetResult::Some(instant) = wall.assume_timezone(zone) else {
        return None;
    };
    DateTime::from_timestamp(instant.unix_timestamp(), instant.nanosecond())
}
fn task_fields(
    task: &Value,
    list: Uuid,
    id: Uuid,
    report: &mut Summary,
    blobs: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Fields> {
    // A malformed optional field must not silently become an empty value.
    // Once confirmed, a corrected copy of this task will be skipped by ID.
    for key in ["isReminderOn", "hasAttachments"] {
        ensure!(
            task[key].is_null() || task[key].is_boolean(),
            "不支持的字段或内容格式：{key}"
        );
    }
    ensure!(
        task["importance"].is_null() || task["importance"].is_string(),
        "不支持的字段或内容格式：importance"
    );
    let body = &task["body"];
    ensure!(
        body.is_null() || body.is_object(),
        "不支持的字段或内容格式：body"
    );
    ensure!(
        body["content"].is_null() || body["content"].is_string(),
        "不支持的字段或内容格式：body.content"
    );
    let done = required(task, "status")? == "completed";
    report.completed += usize::from(done);
    if !matches!(task["status"].as_str(), Some("notStarted" | "completed")) {
        report.warn("其他进度状态按未完成处理");
    }
    let mut fields = Fields::from([
        ("title".into(), json!(required(task, "title")?)),
        ("list".into(), json!(list)),
        ("star".into(), json!(task["importance"] == "high")),
        ("done".into(), json!(done)),
    ]);
    if let Some(note) = body["content"].as_str() {
        if body["contentType"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("html"))
        {
            report.warn("HTML 备注按原始文本保留");
        }
        fields.insert("notes".into(), json!(note));
    }
    if !task["dueDateTime"].is_null() {
        let s = required(&task["dueDateTime"], "dateTime")?;
        let date = s.get(..10).context("无效截止日期")?;
        fields.insert("due".into(), json!(date));
    }
    if task["isReminderOn"] == true {
        if let Some(dt) = graph_instant(&task["reminderDateTime"]) {
            fields.insert("remind".into(), json!(dt.to_rfc3339()));
        } else {
            report.warn("提醒缺少明确时差或使用了尚不支持的时区，已跳过");
        }
    }
    for (key, reason) in [
        ("recurrence", "重复规则已保存，暂不启用"),
        ("categories", "分类已保存，暂不启用"),
        ("linkedResources", "外部链接已保存，暂不启用"),
        ("startDateTime", "开始时间已保存，暂不启用"),
    ] {
        if !task[key].is_null() && !task[key].as_array().is_some_and(Vec::is_empty) {
            report.warn(reason);
        }
    }
    if task["checklistItems"].is_null() {
        report.warn("未提供步骤集合，无法核对步骤");
    }
    for (order, step) in children(task, "checklistItems", false)?.iter().enumerate() {
        let key = format!("step:{}", source_id(id, "step", step)?);
        let value = json!({"title":required(step,"displayName")?,"done":step["isChecked"].as_bool().context("步骤缺少完成状态")?,"created":order});
        ensure!(fields.insert(key, value).is_none(), "步骤标识重复");
        report.steps += 1;
    }
    let files = children(task, "attachments", false)?;
    if (task["hasAttachments"] == true && files.is_empty())
        || (task["hasAttachments"].is_null() && task["attachments"].is_null())
    {
        report.warn("未提供附件数据，无法核对附件");
    }
    let mut file_ids = HashSet::new();
    for file in files {
        ensure!(file.is_object(), "不支持的字段或内容格式：attachments");
        // Metadata-only and oversized attachments also reserve their source IDs.
        if !file["id"].is_null() {
            ensure!(file_ids.insert(required(file, "id")?), "附件标识重复");
        }
        let size = match &file["size"] {
            Value::Null => None,
            n => Some(n.as_u64().context("附件大小不符")?),
        };
        ensure!(
            file["contentBytes"].is_null() || file["contentBytes"].is_string(),
            "附件内容不是有效的 Base64"
        );
        let Some(encoded) = file["contentBytes"].as_str() else {
            if size.is_some_and(|s| s > MAX_FILE as u64) {
                report.warn("附件超过 25 MiB，已跳过");
            } else {
                report.warn("缺少文件内容，已跳过附件");
            }
            continue;
        };
        let bytes = STANDARD
            .decode(encoded)
            .context("附件内容不是有效的 Base64")?;
        if bytes.len() > MAX_FILE {
            report.warn("附件超过 25 MiB，已跳过");
            continue;
        }
        if let Some(size) = size {
            ensure!(bytes.len() as u64 == size, "附件大小不符");
        }
        let hash = digest(&bytes);
        let key = format!("file:{}", source_id(id, "file", file)?);
        let value = json!({"name":required(file,"name")?,"hash":hash,"size":bytes.len()});
        fields.insert(key, value);
        blobs.entry(hash).or_insert(bytes);
        report.attachments += 1;
    }
    Ok(fields)
}
// Keep the complete source metadata separate from the fields clients edit.
// Task documents belong to their own events. Attachment bytes already have
// content-addressed storage, keyed by the stable attachment ID in that event.
fn source_metadata(row: &Value, list_id: Option<&str>, report: &mut Summary) -> Result<Value> {
    let mut source = Value::Object(
        row.as_object()
            .context("导入数据必须是 JSON 对象")?
            .iter()
            .filter(|(key, _)| list_id.is_some() || *key != "tasks")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let mut graph = json!({});
    if let Some(id) = list_id {
        graph["list_id"] = json!(id);
        if let Some(files) = source.get_mut("attachments").and_then(Value::as_array_mut) {
            for file in files.iter_mut().filter_map(Value::as_object_mut) {
                file.remove("contentBytes");
            }
        }
        if row["status"] == "completed" {
            if let Some(time) = graph_instant(&row["completedDateTime"])
                .map(|dt| dt.timestamp_millis())
                .filter(|ms| (1..=253402300799999).contains(ms))
            {
                graph["completed_at"] = json!(time);
            } else {
                report.warn("完成时间缺失或无法确定，已保留完成状态");
            }
        }
    }
    graph["source"] = source;
    Ok(graph)
}

fn known_items(db: &Connection) -> Result<BTreeMap<String, (i64, bool)>> {
    let mut query = db.prepare(
        "SELECT item, max(ms), max(json_type(body,'$.changes.graph') IS NOT NULL)
         FROM events GROUP BY item",
    )?;
    Ok(query
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?)
}

// The same compact representation is measured by import_graph_snapshot. Keep
// the full selection, including duplicates and file bytes, out of the receipt.
pub(crate) fn export_graph_snapshot(snapshot: &Value, path: &Path) -> Result<Value> {
    children(snapshot, "value", true)?;
    ensure!(
        !has_next_page(snapshot),
        "数据仍含有分页链接，请合并所有页面后再导入"
    );
    crate::store::write_atomic_with(path, |file| {
        let mut writer = io::BufWriter::new(file);
        serde_json::to_writer(&mut writer, snapshot)?;
        writer.flush()?;
        ensure!(
            writer.get_ref().metadata()?.len() <= MAX_INPUT,
            "导入数据不能超过 64 MiB"
        );
        Ok(())
    })?;
    Ok(json!(true))
}

pub fn import_graph(store: &mut Store, path: &Path, proof: Option<&str>) -> Result<Value> {
    let mut raw = Vec::new();
    let file = File::open(path).context("无法读取文件")?;
    ensure!(
        file.metadata().context("无法读取文件")?.is_file(),
        "请选择普通 JSON 文件"
    );
    file.take(MAX_INPUT + 1)
        .read_to_end(&mut raw)
        .context("无法读取文件")?;
    ensure!(raw.len() as u64 <= MAX_INPUT, "导入文件不能超过 64 MiB");
    let source = digest(&raw);
    let doc: Value = serde_json::from_slice(raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw))
        .context("无法解析导入文件")?;
    drop(raw);
    import_document(store, &doc, source, proof)
}

// Hash the compact JSON directly, without allocating a second copy of the attachments.
#[derive(Default)]
struct SnapshotDigest {
    hash: Sha256,
    size: u64,
}
impl Write for SnapshotDigest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.size += bytes.len() as u64;
        if self.size > MAX_INPUT {
            return Err(io::Error::other("导入数据不能超过 64 MiB"));
        }
        self.hash.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn import_graph_snapshot(
    store: &mut Store,
    snapshot: &Value,
    proof: Option<&str>,
) -> Result<Value> {
    ensure!(snapshot.is_object(), "导入数据必须是 JSON 对象");
    let mut source = SnapshotDigest::default();
    serde_json::to_writer(&mut source, snapshot)?;
    import_document(
        store,
        snapshot,
        format!("{:x}", source.hash.finalize()),
        proof,
    )
}

fn import_document(
    store: &mut Store,
    doc: &Value,
    source: String,
    proof: Option<&str>,
) -> Result<Value> {
    ensure!(
        !has_next_page(doc),
        "数据仍含有分页链接，请合并所有页面后再导入"
    );
    let tx = store.db.unchecked_transaction()?;
    let existing = known_items(&tx)?;
    let mut seen = HashSet::new();
    let mut report = Summary::default();
    let mut pending = Vec::new();
    let mut blobs = BTreeMap::new();
    let now = Utc::now().timestamp_millis();
    let mut record = |item,
                      kind,
                      mut changes: Fields,
                      ms,
                      graph: Value,
                      blobs: &mut BTreeMap<String, Vec<u8>>|
     -> Result<()> {
        changes.insert("graph".into(), graph);
        let mut event = Event {
            id: Uuid::new_v4(),
            item,
            kind,
            ms,
            changes,
            parents: BTreeMap::new(),
        };
        // Large notes or extension data can exceed the event size when
        // duplicated inline. Store the original JSON in ordered blob parts.
        if serde_json::to_vec(&event)?.len() > MAX_EVENT {
            let graph = event.changes.get_mut("graph").unwrap();
            let source = graph.as_object_mut().unwrap().remove("source").unwrap();
            let mut parts = Vec::new();
            for chunk in serde_json::to_vec(&source)?.chunks(MAX_FILE) {
                let hash = digest(chunk);
                blobs.entry(hash.clone()).or_insert_with(|| chunk.to_vec());
                parts.push(hash);
            }
            graph["parts"] = json!(parts);
        }
        event.validate()?;
        pending.push(event);
        Ok(())
    };
    for list in children(doc, "value", true)? {
        let id = source_id(Uuid::nil(), "list", list)?;
        let display_name = required(list, "displayName")?;
        ensure!(
            list["isShared"].is_null() || list["isShared"].is_boolean(),
            "不支持的字段或内容格式：isShared"
        );
        ensure!(seen.insert(id), "列表标识重复");
        let known = existing.get(&id.to_string());
        let deleted = known.is_some() && !list_available(&tx, id)?;
        match known {
            Some((_, true)) => report.skipped += 1,
            previous => {
                let (fields, ms) = if let Some((last, _)) = previous {
                    report.backfilled += 1;
                    (Fields::new(), now.max(*last + 1))
                } else {
                    report.lists += 1;
                    if list["isShared"] == true {
                        report.warn("共享清单按个人清单导入");
                    }
                    (Fields::from([("title".into(), json!(display_name))]), now)
                };
                record(
                    id,
                    Entity::List,
                    fields,
                    ms,
                    source_metadata(list, None, &mut report)?,
                    &mut blobs,
                )?;
            }
        }
        for task in children(list, "tasks", true)? {
            let key = source_id(id, "task", task)?;
            ensure!(seen.insert(key), "任务标识重复");
            let previous = existing.get(&key.to_string());
            if previous.is_some() || deleted {
                // The exported snapshot includes skipped tasks. Validate their
                // steps and files without counting or installing them.
                let fields =
                    task_fields(task, id, key, &mut Summary::default(), &mut BTreeMap::new())?;
                Event::validate_fields(&Entity::Task, &fields)?;
            }
            let (fields, ms) = match previous {
                Some((_, true)) => {
                    report.skipped += 1;
                    continue;
                }
                Some((last, false)) => {
                    report.backfilled += 1;
                    (Fields::new(), now.max(*last + 1))
                }
                None if deleted => {
                    report.skipped += 1;
                    report.warn("目标清单已删除，已跳过新任务。请先恢复清单再导入。");
                    continue;
                }
                None => {
                    report.tasks += 1;
                    let fields = task_fields(task, id, key, &mut report, &mut blobs)?;
                    let ms = task["createdDateTime"]
                        .as_str()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|d| d.timestamp_millis())
                        .filter(|ms| (1..253402300799999).contains(ms))
                        .unwrap_or(now);
                    (fields, ms)
                }
            };
            let graph = source_metadata(task, Some(required(list, "id")?), &mut report)?;
            record(key, Entity::Task, fields, ms, graph, &mut blobs)?;
        }
    }
    let signature = digest(&serde_json::to_vec(&(
        store.identity()?,
        source,
        &report,
        pending.iter().map(|e| e.item).collect::<Vec<_>>(),
    ))?);
    if let Some(confirm) = proof {
        ensure!(confirm == signature, "导入数据或资料库已变化，请重新预览");
        for (hash, bytes) in blobs {
            store.save_blob(&hash, &bytes)?;
        }
        for op in pending {
            insert(&tx, &op, false)?;
        }
        tx.commit()?;
    }
    Ok(json!({"proof":signature,"summary":report}))
}
