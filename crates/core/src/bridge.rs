//! JSON interface for native callers. One UTF-8 request owns one database connection.
//! No background work survives the response. Use a worker thread for network calls.
use crate::{
    store::{InvalidWorkspace, Store},
    sync::Remote,
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    path::Path,
};

pub fn execute(req: Value) -> Result<Value> {
    // Older callers omit language and keep the original Chinese diagnostics.
    let Some(language) = req["language"].as_str() else {
        return run(req);
    };
    let english = !language.starts_with("zh");
    let mut result = run(req).map_err(|e| {
        if !english {
            return e;
        }
        let message = e
            .chain()
            .map(|cause| crate::language::english(&cause.to_string()).into_owned())
            .collect::<Vec<_>>()
            .join(": ");
        if e.is::<InvalidWorkspace>() {
            anyhow::Error::new(InvalidWorkspace(message))
        } else {
            anyhow::anyhow!(message)
        }
    })?;
    if let Some(warnings) = result
        .pointer_mut("/summary/warnings")
        .and_then(Value::as_object_mut)
    {
        *warnings = std::mem::take(warnings)
            .into_iter()
            .map(|(reason, count)| (crate::language::import_warning(reason, english), count))
            .collect();
    }
    Ok(result)
}

pub(crate) fn open_workspace(root: &Path, req: &Value) -> Result<Store> {
    let workspace = match &req["workspace"] {
        Value::Null => None,
        other => Some(other.as_str().context("缺少参数 workspace")?),
    };
    Store::open_workspace(root, workspace)
}

fn run(req: Value) -> Result<Value> {
    let field = |k: &str| req[k].as_str().with_context(|| format!("缺少参数 {k}"));
    let remote = || Remote::new(field("url")?, field("token")?);
    if req["op"] == "logout" {
        remote()?.logout()?;
        return Ok(json!(true));
    }
    let root = Path::new(field("root")?);
    let op = field("op")?;
    if op.starts_with("ms_todo_") {
        return crate::microsoft::run(root, &req);
    }
    // Windows owns its preview, including files added in the recovery dialog.
    if op == "export_graph" {
        return crate::migration::export_graph_snapshot(
            req.get("snapshot").context("缺少参数 snapshot")?,
            Path::new(field("path")?),
        );
    }
    if matches!(op, "register" | "login") {
        return crate::sync::authenticate(
            root,
            field("url")?,
            field("username")?,
            field("password")?,
            op == "register",
        );
    }
    let mut local = open_workspace(root, &req)?;
    match op {
        "snapshot" => local.snapshot(),
        "preview_import" => {
            crate::migration::import_graph(&mut local, Path::new(field("path")?), None)
        }
        "confirm_import" => crate::migration::import_graph(
            &mut local,
            Path::new(field("path")?),
            Some(field("proof")?),
        ),
        "preview_graph" | "confirm_graph" => {
            let snapshot = req.get("snapshot").context("缺少参数 snapshot")?;
            let proof = if op == "confirm_graph" {
                Some(field("proof")?)
            } else {
                None
            };
            crate::migration::import_graph_snapshot(&mut local, snapshot, proof)
        }
        "edit" => {
            let kind = serde_json::from_value(req["kind"].clone())?;
            let id = serde_json::from_value(req["id"].clone())?;
            let fields = serde_json::from_value(req["changes"].clone())?;
            let expected = serde_json::from_value(req["expected"].clone())?;
            Ok(json!({"id":local.edit_observed(kind,id,fields,expected)?}))
        }
        "set_deleted" => {
            let kind = serde_json::from_value(req["kind"].clone())?;
            let id = serde_json::from_value(req["id"].clone())?;
            let deleted = serde_json::from_value(req["deleted"].clone())?;
            let expected = serde_json::from_value(req["expected"].clone())?;
            Ok(json!({"event":local.set_deleted(kind, id, deleted, expected)?}))
        }
        "attach" => {
            Ok(json!({"hash":local.attach(field("id")?.parse()?,Path::new(field("path")?))?}))
        }
        "export" => {
            let hash = field("hash")?;
            let data = match local.blob(hash) {
                Ok(bytes) => bytes,
                // The cached file can disappear while the save picker is open.
                // An offline export has no remote from which to recover it.
                Err(e) if req["url"].is_null() && req["token"].is_null() => {
                    return Err(e.context("本机附件缺失或损坏，请恢复原件后重试。"));
                }
                Err(_) => {
                    remote()?.download(&local, hash)?;
                    local.blob(hash)?
                }
            };
            let dest = Path::new(field("path")?);
            crate::store::write_atomic(dest, &data).context("无法保存文件")?;
            Ok(json!(true))
        }
        "sync" => remote()?.sync(&mut local),
        _ => bail!("未知操作"),
    }
}

/// # Safety
/// `request` must point to a live NUL-terminated UTF-8 string through this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayplify_call(request: *const c_char) -> *mut c_char {
    let mut english = false;
    let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Value> {
        anyhow::ensure!(!request.is_null(), "请求为空");
        let req: Value = serde_json::from_slice(unsafe { CStr::from_ptr(request) }.to_bytes())?;
        english = req["language"]
            .as_str()
            .is_some_and(|v| !v.starts_with("zh"));
        execute(req)
    }));
    let result = match value {
        Ok(Ok(v)) => json!({"data":v}),
        Ok(Err(e)) if e.is::<InvalidWorkspace>() => {
            json!({"error":e.to_string(), "error_code":"invalid_workspace"})
        }
        Ok(Err(e)) => json!({"error":format!("{e:#}")}),
        Err(_) if english => json!({"error":crate::language::english("核心处理失败")}),
        Err(_) => json!({"error":"核心处理失败"}),
    };
    CString::new(result.to_string()).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// Accepts only an unfreed pointer returned by `dayplify_call` or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayplify_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) });
    }
}
