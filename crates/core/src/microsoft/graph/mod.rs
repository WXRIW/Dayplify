//! Read Microsoft Graph To Do for a single preview. Keep the token in the
//! HTTP transport and never return server error bodies, hints or URLs to UI.
#[cfg(test)]
mod tests;

use super::CANCELLED;
use crate::model::MAX_FILE;
use anyhow::{Context, Result, anyhow, bail, ensure};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use reqwest::{Url, blocking::Client, header::RETRY_AFTER};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::HashSet,
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

const LISTS: &str = "https://graph.microsoft.com/v1.0/me/todo/lists";
const EXPAND: &str = "$expand=checklistItems,linkedResources&$top=100";
const LIMIT: usize = 64 * 1024 * 1024;
const INVALID: &str = "Microsoft To Do 返回的数据不完整或格式异常，请重试";
const UNAVAILABLE: &str = "无法读取 Microsoft To Do 数据，请检查网络后重试";
const BUSY: &str = "Microsoft To Do 服务繁忙，请稍后重试";
const REJECTED: &str = "Microsoft 授权已失效或权限不足，请重新登录并允许 Tasks.Read";
const TOO_LARGE: &str = "本次读取超过 64 MiB，请分批选择列表或取消包含附件";

pub(super) fn lists(client: &Client, token: &str, cancelled: &AtomicBool) -> Result<Vec<Value>> {
    Graph::new(client, token, cancelled).lists()
}

pub(super) fn snapshot(
    client: &Client,
    token: &str,
    lists: &[Value],
    attachments: bool,
    cancelled: &AtomicBool,
) -> Result<Value> {
    Graph::new(client, token, cancelled).snapshot(lists, attachments)
}

fn required<'a>(row: &'a Value, key: &str) -> Result<&'a str> {
    row[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .context(INVALID)
}

fn segment(row: &Value) -> Result<String> {
    const ENCODE: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    let id = required(row, "id")?;
    ensure!(!matches!(id, "." | ".."), INVALID);
    Ok(utf8_percent_encode(id, ENCODE).to_string())
}

// Treat the paging query as opaque. Graph may vary percent encoding of IDs,
// so compare decoded segments individually without turning %2F into a separator.
fn continuation(link: &str, expected: &Url) -> Result<Url> {
    let url = Url::parse(link).map_err(|_| anyhow!(INVALID))?;
    let same_path = url
        .path()
        .split('/')
        .map(|s| percent_decode_str(s).collect::<Vec<_>>())
        .eq(expected
            .path()
            .split('/')
            .map(|s| percent_decode_str(s).collect::<Vec<_>>()));
    ensure!(
        url.origin() == expected.origin()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && same_path,
        INVALID
    );
    Ok(url)
}

#[derive(Deserialize)]
struct Page {
    value: Vec<Value>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
}

struct Reply {
    status: u16,
    retry_after: Option<u64>,
    length: Option<u64>,
    body: Box<dyn Read>,
}

type Get<'a> = dyn FnMut(&Url) -> Result<Reply> + 'a;

struct Graph<'a> {
    get: Box<Get<'a>>,
    cancelled: &'a AtomicBool,
    remaining: usize,
}

impl<'a> Graph<'a> {
    fn new(client: &'a Client, token: &'a str, cancelled: &'a AtomicBool) -> Self {
        // microsoft::http_client disables redirects for all authenticated calls.
        let get = move |url: &Url| {
            let response = client
                .get(url.clone())
                .bearer_auth(token)
                .send()
                .map_err(|_| anyhow!(UNAVAILABLE))?;
            Ok(Reply {
                status: response.status().as_u16(),
                retry_after: response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse().ok()),
                length: response.content_length(),
                body: Box::new(response),
            })
        };
        Self {
            get: Box::new(get),
            cancelled,
            remaining: LIMIT,
        }
    }

    fn check(&self) -> Result<()> {
        ensure!(!self.cancelled.load(Ordering::Relaxed), CANCELLED);
        Ok(())
    }

    fn read<T: DeserializeOwned>(&mut self, mut url: Url, mut expand: bool) -> Result<T> {
        let mut retries = 0;
        let mut reply = loop {
            self.check()?;
            let response = (self.get)(&url)?;
            self.check()?;
            match response.status {
                200 => break response,
                401 | 403 => bail!(REJECTED),
                // Some accounts reject $expand. Fetch missing children separately.
                400 | 501 if expand => {
                    url.set_query(None);
                    expand = false;
                }
                429 | 502 | 503 | 504 => {
                    let wait = response.retry_after.unwrap_or(1 << retries);
                    ensure!(retries < 3 && wait <= 120, BUSY);
                    drop(response);
                    retries += 1;
                    for _ in 0..wait * 10 {
                        self.check()?;
                        thread::sleep(Duration::from_millis(100));
                    }
                }
                _ => bail!(UNAVAILABLE),
            }
        };

        // Count actual bytes across all responses, including chunked bodies.
        ensure!(
            reply.length.is_none_or(|n| n <= self.remaining as u64),
            TOO_LARGE
        );
        let mut bytes = Vec::with_capacity(reply.length.unwrap_or(0) as usize);
        let mut chunk = [0; 16 * 1024];
        loop {
            self.check()?;
            let count = reply
                .body
                .read(&mut chunk)
                .map_err(|_| anyhow!(UNAVAILABLE))?;
            if count == 0 {
                break;
            }
            self.remaining = self.remaining.checked_sub(count).context(TOO_LARGE)?;
            bytes.extend_from_slice(&chunk[..count]);
        }
        self.check()?;
        serde_json::from_slice(&bytes).map_err(|_| anyhow!(INVALID))
    }

    // Expanded children can be complete, paged or missing. Only the last case
    // should trigger a request for the collection's first page.
    fn collection(
        &mut self,
        path: &str,
        expand: bool,
        initial: Option<Page>,
    ) -> Result<Vec<Value>> {
        let base = Url::parse(path).map_err(|_| anyhow!(INVALID))?;
        let mut seen = HashSet::from([base.clone()]);
        let mut page = match initial {
            Some(page) => page,
            None => {
                let mut first = base.clone();
                if expand {
                    first.set_query(Some(EXPAND));
                    seen.insert(first.clone());
                }
                self.read(first, expand)?
            }
        };
        let mut rows = page.value;
        while let Some(next) = page.next {
            let url = continuation(&next, &base)?;
            ensure!(seen.insert(url.clone()), INVALID);
            page = self.read(url, false)?;
            rows.extend(page.value);
        }
        let mut ids = HashSet::new();
        for row in &rows {
            ensure!(ids.insert(required(row, "id")?), INVALID);
        }
        Ok(rows)
    }

    fn lists(&mut self) -> Result<Vec<Value>> {
        let rows = self.collection(LISTS, false, None)?;
        for list in &rows {
            required(list, "displayName")?;
            ensure!(
                list["isShared"].is_null() || list["isShared"].is_boolean(),
                INVALID
            );
        }
        Ok(rows)
    }

    fn children(&mut self, task: &mut Value, path: &str, key: &str) -> Result<Vec<Value>> {
        let row = task.as_object_mut().context(INVALID)?;
        let next = match row.remove(&format!("{key}@odata.nextLink")) {
            None | Some(Value::Null) => None,
            Some(Value::String(link)) => Some(link),
            _ => bail!(INVALID),
        };
        let initial = match row.remove(key) {
            None | Some(Value::Null) if next.is_none() => None,
            Some(Value::Array(value)) => Some(Page { value, next }),
            _ => bail!(INVALID),
        };
        self.collection(&format!("{path}/{key}"), false, initial)
    }

    fn files(&mut self, task: &mut Value, path: &str) -> Result<()> {
        ensure!(
            task["hasAttachments"].is_null() || task["hasAttachments"].is_boolean(),
            INVALID
        );
        if task["hasAttachments"] == false
            && task["attachments"].is_null()
            && task["attachments@odata.nextLink"].is_null()
        {
            return Ok(());
        }
        let mut files = self.children(task, path, "attachments")?;
        ensure!(task["hasAttachments"] != true || !files.is_empty(), INVALID);
        for file in &mut files {
            self.check()?;
            ensure!(file["size"].is_null() || file["size"].is_u64(), INVALID);
            if file["size"].as_u64().is_some_and(|n| n > MAX_FILE as u64) {
                // Leave the metadata for the importer's skipped-file warning.
                file.as_object_mut()
                    .context(INVALID)?
                    .remove("contentBytes");
                continue;
            }
            if file["contentBytes"].is_null() {
                let url = Url::parse(&format!("{path}/attachments/{}", segment(file)?))
                    .map_err(|_| anyhow!(INVALID))?;
                let detail: serde_json::Map<String, Value> = self.read(url, false)?;
                ensure!(detail.get("id") == file.get("id"), INVALID);
                // The merge below keeps the listing's non-null fields. Never
                // discard a conflicting size supplied alongside the bytes.
                if let Some(size) = detail.get("size").filter(|v| !v.is_null()) {
                    ensure!(
                        size.is_u64() && (file["size"].is_null() || file["size"] == *size),
                        INVALID
                    );
                }
                let metadata = file.as_object_mut().context(INVALID)?;
                for (key, value) in detail {
                    if metadata.get(&key).is_none_or(Value::is_null) {
                        metadata.insert(key, value);
                    }
                }
            }
            // An empty Graph response is only a verified file if its size is zero.
            let encoded = file["contentBytes"].as_str().context(INVALID)?;
            ensure!(!encoded.is_empty() || file["size"] == 0, INVALID);
        }
        task["attachments"] = Value::Array(files);
        Ok(())
    }

    fn snapshot(&mut self, lists: &[Value], attachments: bool) -> Result<Value> {
        let mut selected = Vec::with_capacity(lists.len());
        for list in lists {
            self.check()?;
            let path = format!("{LISTS}/{}/tasks", segment(list)?);
            let mut tasks = self.collection(&path, true, None)?;
            for task in &mut tasks {
                self.check()?;
                let url = format!("{path}/{}", segment(task)?);
                let steps = self.children(task, &url, "checklistItems")?;
                task["checklistItems"] = Value::Array(steps);
                let links = self.children(task, &url, "linkedResources")?;
                task["linkedResources"] = Value::Array(links);
                if attachments {
                    self.files(task, &url)?;
                } else {
                    // Keep hasAttachments for the import preview.
                    let row = task.as_object_mut().context(INVALID)?;
                    row.remove("attachments");
                    row.remove("attachments@odata.nextLink");
                }
            }
            let mut list = list.clone();
            list["tasks"] = Value::Array(tasks);
            selected.push(list);
        }
        self.check()?;
        let mut document = Value::Object(Default::default());
        document["value"] = Value::Array(selected);
        Ok(document)
    }
}
