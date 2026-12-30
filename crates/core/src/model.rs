use crate::merge::History;
use anyhow::{Result, ensure};
use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub type Fields = BTreeMap<String, Value>;
pub const MAX_EVENT: usize = 192 * 1024;
pub const MAX_FILE: usize = 25 * 1024 * 1024;
pub(crate) const MAX_NOTES: usize = 100_000;
pub const BATCH: usize = 32;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Entity {
    Group,
    List,
    Task,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: Uuid,
    pub item: Uuid,
    pub kind: Entity,
    pub ms: i64,
    pub changes: Fields,
    pub parents: BTreeMap<String, Uuid>,
}

pub fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
}

impl Event {
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.blobs().map(|(hash, _)| hash)
    }

    /// File attachments declare their size. Graph source chunks only carry a hash.
    pub fn blobs(&self) -> impl Iterator<Item = (&str, Option<u64>)> {
        self.changes
            .iter()
            .filter(|(k, _)| k.starts_with("file:"))
            .filter_map(|(_, v)| Some((v["hash"].as_str()?, v["size"].as_u64())))
            .chain(
                self.changes
                    .get("graph")
                    .and_then(|v| v["parts"].as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|hash| (hash, None)),
            )
    }

    pub fn validate(&self) -> Result<()> {
        ensure!((1..=253402300799999).contains(&self.ms), "无效的修改时间");
        ensure!(
            !self.changes.is_empty() && serde_json::to_vec(self)?.len() <= MAX_EVENT,
            "修改为空或过长"
        );
        Self::validate_fields(&self.kind, &self.changes)
    }

    pub fn validate_fields(kind: &Entity, changes: &Fields) -> Result<()> {
        for (key, value) in changes {
            let s = value.as_str().unwrap_or("");
            let valid = match key.as_str() {
                "title" => !s.trim().is_empty() && s.len() <= 4096,
                "deleted" => value.is_boolean(),
                _ if *kind == Entity::Group => false,
                "group" if *kind == Entity::List => value.is_null() || Uuid::parse_str(s).is_ok(),
                "graph" => {
                    let valid_source = match (&value["source"], &value["parts"]) {
                        (Value::Object(_), Value::Null) => true,
                        (Value::Null, Value::Array(parts)) => {
                            (1..=3).contains(&parts.len())
                                && parts.iter().all(|p| p.as_str().is_some_and(valid_hash))
                        }
                        _ => false,
                    };
                    valid_source
                        && (value["completed_at"].is_null()
                            || matches!(value["completed_at"].as_i64(), Some(1..=253402300799999)))
                }
                _ if *kind == Entity::List => false,
                "notes" => value.is_string() && s.len() <= MAX_NOTES,
                "list" => s == "inbox" || Uuid::parse_str(s).is_ok(),
                "due" | "day" | "excluded_day" => {
                    value.is_null()
                        || (s.len() == 10
                            && !s.starts_with("0000")
                            && NaiveDate::parse_from_str(s, "%Y-%m-%d")
                                .is_ok_and(|date| date.to_string() == s))
                }
                "remind" => value.is_null() || DateTime::parse_from_rfc3339(s).is_ok(),
                "done" | "star" => value.is_boolean(),
                _ if key.starts_with("step:") && Uuid::parse_str(&key[5..]).is_ok() => {
                    value.is_null()
                        || (value["title"]
                            .as_str()
                            .is_some_and(|t| !t.trim().is_empty() && t.len() <= 4096)
                            && value["done"].is_boolean()
                            && (value["created"].is_null() || value["created"].is_i64()))
                }
                _ if key.starts_with("file:") && Uuid::parse_str(&key[5..]).is_ok() => {
                    value.is_null()
                        || (value["hash"].as_str().is_some_and(valid_hash)
                            && value["size"].as_u64().is_some_and(|n| n <= MAX_FILE as u64)
                            && value["name"].as_str().is_some_and(|t| {
                                !t.is_empty()
                                    && t.len() <= 1024
                                    && !t.contains(['/', '\\', ':', '\0'])
                            }))
                }
                _ => false,
            };
            ensure!(valid, "不支持的字段或内容格式：{key}");
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Record {
    pub id: Uuid,
    pub fields: Fields,
    pub created: i64,
    pub updated: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    pub deleted_at: Option<i64>,
    pub heads: BTreeMap<String, Uuid>,
    pub conflicts: Vec<Value>,
    #[serde(skip)]
    pub(crate) history: BTreeMap<String, History>,
}

#[derive(Debug, Default, Serialize)]
pub struct Workspace {
    pub tasks: BTreeMap<Uuid, Record>,
    pub lists: BTreeMap<Uuid, Record>,
    pub groups: BTreeMap<Uuid, Record>,
}

fn mergeable(field: &str) -> bool {
    field == "notes" || field.starts_with("step:")
}

impl Workspace {
    pub fn get(&self, kind: &Entity, id: &Uuid) -> Option<&Record> {
        match kind {
            Entity::Task => self.tasks.get(id),
            Entity::List => self.lists.get(id),
            Entity::Group => self.groups.get(id),
        }
    }

    // All replicas fold an identical order, independent of upload order. A field's
    // parent is the value actually observed by the editor, not the last network ack.
    pub fn apply(&mut self, mut event: Event) -> Result<()> {
        let items = match event.kind {
            Entity::Task => &mut self.tasks,
            Entity::List => &mut self.lists,
            Entity::Group => &mut self.groups,
        };
        let item = items.entry(event.item).or_insert_with(|| Record {
            id: event.item,
            created: event.ms,
            ..Record::default()
        });
        // Keep source documents in the event log, out of editable fields and UI snapshots.
        let graph = event.changes.remove("graph");
        if graph.is_some() && !item.fields.is_empty() {
            // Independent offline imports use the same item ID. A later import
            // may add missing fields, but must not replace edits or tombstones.
            // Keep its original values as bases for edits made on that device.
            for (field, value) in &event.changes {
                if mergeable(field) && item.fields.contains_key(field) {
                    item.history.entry(field.clone()).or_default().remember(
                        event.id,
                        value.clone(),
                        None,
                    );
                }
            }
            event
                .changes
                .retain(|key, _| !item.fields.contains_key(key));
        }
        if let Some(done) = event.changes.get("done")
            && item.fields.get("done") != Some(done)
        {
            item.completed_at = (done == true && !item.fields.is_empty()).then_some(event.ms);
        }
        // Older imports had only the done flag. A metadata-only reimport can
        // fill that gap but must never undo a local reopen or recompletion.
        if let Some(source) = graph
            && item.completed_at.is_none()
            && event
                .changes
                .get("done")
                .or_else(|| item.fields.get("done"))
                == Some(&Value::Bool(true))
        {
            item.completed_at = source["completed_at"].as_i64();
        }
        if event.changes.is_empty() {
            return Ok(());
        }
        item.updated = event.ms;
        for (name, mut value) in event.changes {
            // UI clients compare these references to serialized IDs as strings.
            // Normalize on replay so older records work without rewriting events.
            if matches!(name.as_str(), "list" | "group")
                && let Some(id) = value.as_str().and_then(|s| Uuid::parse_str(s).ok())
            {
                value = json!(id);
            }
            ensure!(name != "notes" || value.is_string(), "无效备注");
            let previous = item.heads.get(&name).copied();
            let (head, conflict) = if mergeable(&name) {
                item.history
                    .entry(name.clone())
                    .or_default()
                    .apply(&name, event.id, &event.parents, previous, &mut value)
                    .unwrap_or((event.id, true))
            } else {
                let conflict = previous.is_some()
                    && event.parents.get(&name).copied() != previous
                    && item.fields[&name] != value;
                (event.id, conflict)
            };
            if conflict {
                item.conflicts
                    .push(json!({"field":name,"value":item.fields[&name],"version":previous}));
            }
            if name == "deleted" {
                item.deleted_at = if value == true { Some(event.ms) } else { None };
            }
            item.heads.insert(name.clone(), head);
            item.fields.insert(name, value);
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Exchange {
    pub instance: Uuid,
    pub generation: Uuid,
    pub after: i64,
    pub push: Vec<Event>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Page {
    pub instance: Uuid,
    pub generation: Uuid,
    pub cursor: i64,
    pub events: Vec<Event>,
    pub more: bool,
    // Older protocol-1 servers only returned a page of the shared log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<Vec<Uuid>>,
}

impl Page {
    pub(crate) fn validate_for(&self, sent: &Exchange) -> Result<()> {
        const INVALID: &str = "无效的同步应答";
        ensure!(
            self.instance == sent.instance && self.generation == sent.generation,
            INVALID
        );
        // SQLite sequences can have gaps after retries, but each returned
        // operation must occupy a distinct position after our cursor.
        let count = self.events.len();
        ensure!(count <= BATCH && (!self.more || count == BATCH), INVALID);
        ensure!(
            self.cursor.saturating_sub(sent.after) >= count as i64
                && (count != 0 || self.cursor == sent.after),
            INVALID
        );
        let ids: HashSet<_> = self.events.iter().map(|event| event.id).collect();
        ensure!(ids.len() == count, INVALID);
        if let Some(accepted) = &self.accepted {
            ensure!(
                accepted
                    .iter()
                    .copied()
                    .eq(sent.push.iter().map(|event| event.id)),
                INVALID
            );
        }
        // A retry may refer to operations already before the cursor. Only a
        // complete log from position zero is guaranteed to echo every push.
        if sent.after == 0 && !self.more {
            ensure!(
                sent.push.iter().all(|event| ids.contains(&event.id)),
                INVALID
            );
        }
        Ok(())
    }
}
