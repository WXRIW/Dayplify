use crate::{
    model::*,
    store::{Store, profile_key},
};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    StatusCode, Url,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde_json::{Value, json};
use std::{collections::HashMap, io::Read, path::Path, time::Duration};
use uuid::Uuid;

pub struct Remote {
    client: Client,
    url: String,
    token: String,
}

struct ServerInfo {
    instance: Uuid,
    generation: Uuid,
    list_groups: bool,
    sync_receipts: bool,
}

pub fn valid_credentials(username: &str, password: &str) -> bool {
    (3..=32).contains(&username.len())
        && username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && (8..=128).contains(&password.chars().count())
}

const CONNECTION_ERROR: &str = "无法连接服务器，请检查网络后重试。";

fn checked(response: Response) -> Result<Response> {
    ensure!(
        response.status() != StatusCode::TOO_MANY_REQUESTS,
        "请求过于频繁，请稍后再试。"
    );
    ensure!(
        response.status() != StatusCode::UNAUTHORIZED,
        "本次登录已失效，请重新登录。"
    );
    ensure!(
        !response.status().is_redirection(),
        "请直接填写服务器的最终地址"
    );
    response
        .error_for_status()
        .context("服务器未能完成请求，请稍后重试。")
}

fn bytes(response: Response, max: usize) -> Result<Vec<u8>> {
    let response = checked(response)?;
    let mut buf = Vec::new();
    response
        .take((max + 1) as u64)
        .read_to_end(&mut buf)
        .context("无法读取服务器响应，请重试。")?;
    ensure!(buf.len() <= max, "服务器返回内容过大");
    Ok(buf)
}
fn endpoint(url: &str) -> Result<(Client, String)> {
    let uri = Url::parse(url.trim()).context("请输入有效的服务器地址。")?;
    ensure!(
        uri.username().is_empty()
            && uri.password().is_none()
            && uri.query().is_none()
            && uri.fragment().is_none(),
        "请填写不包含登录信息和参数的服务器地址"
    );
    let local = matches!(uri.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    ensure!(
        uri.host_str().is_some() && (uri.scheme() == "https" || (local && uri.scheme() == "http")),
        "远程服务器需要 HTTPS"
    );
    let mut builder = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(60));
    if local {
        builder = builder.no_proxy();
    }
    Ok((
        builder.build().context(CONNECTION_ERROR)?,
        uri.to_string().trim_end_matches('/').into(),
    ))
}

#[derive(serde::Deserialize)]
struct Login {
    account_id: Uuid,
    username: String,
    token: String,
}

/// A server never supplies a local path. Both a different server and a newly
/// created account with a reused username must select fresh local storage.
pub fn authenticate(
    root: &Path,
    url: &str,
    username: &str,
    password: &str,
    register: bool,
) -> Result<Value> {
    let (client, url) = endpoint(url)?;
    let username = username.trim();
    ensure!(
        valid_credentials(username, password),
        "用户名应为 3 至 32 位英文字母、数字、下划线、点或连字符，密码应为 8 至 128 个字符"
    );
    let action = if register { "register" } else { "login" };
    let res = client
        .post(format!("{url}/v1/{action}"))
        .header("x-dayplify-platform", std::env::consts::OS)
        .json(&json!({"username": username, "password": password}))
        .send()
        .context(CONNECTION_ERROR)?;
    match res.status() {
        StatusCode::FORBIDDEN if register => bail!("此服务器已关闭注册"),
        StatusCode::CONFLICT if register => bail!("用户名已被使用"),
        StatusCode::INSUFFICIENT_STORAGE if register => bail!("此服务器的账号数量已达上限"),
        StatusCode::UNAUTHORIZED => bail!("用户名或密码错误"),
        _ => {}
    }
    let login: Login = serde_json::from_slice(&bytes(res, 4096)?)?;
    ensure!(
        login.username.eq_ignore_ascii_case(username)
            && login.token.len() == 67
            && login.token.strip_prefix("dp_").is_some_and(valid_hash),
        "服务器返回了无效的登录信息"
    );
    let profile = profile_key(&url, login.account_id);
    if let Err(error) = Store::open(root.join(&profile))
        .and_then(|mut store| store.bind(&url, login.account_id, false))
    {
        // No caller will receive this token. Revoke only the new session and
        // preserve the original storage error even if the server goes offline.
        let _ = Remote {
            client,
            url,
            token: login.token,
        }
        .logout();
        return Err(error);
    }
    Ok(
        json!({"url": url, "username": login.username, "account_id": login.account_id,
        "token":login.token, "profile":profile}),
    )
}

impl Remote {
    pub fn new(url: &str, token: &str) -> Result<Self> {
        let (client, url) = endpoint(url)?;
        ensure!(!token.trim().is_empty(), "请先登录");
        Ok(Self {
            client,
            url,
            token: token.trim().to_owned(),
        })
    }
    pub fn logout(&self) -> Result<()> {
        let res = self
            .client
            .post(format!("{}/v1/logout", self.url))
            .bearer_auth(&self.token)
            .send()
            .context(CONNECTION_ERROR)?;
        if res.status() != StatusCode::UNAUTHORIZED {
            checked(res)?;
        }
        Ok(())
    }
    pub fn check(&self) -> Result<Uuid> {
        Ok(self.info()?.instance)
    }
    fn info(&self) -> Result<ServerInfo> {
        let res = self
            .client
            .get(format!("{}/v1/info", self.url))
            .bearer_auth(&self.token)
            .send()
            .context(CONNECTION_ERROR)?;
        let body: Value = serde_json::from_slice(&bytes(res, 4096)?)?;
        ensure!(body["protocol"] == 1, "服务器不支持此协议");
        let uuid = |key: &str| -> Result<Uuid> {
            Ok(body[key].as_str().context("服务器不支持此协议")?.parse()?)
        };
        Ok(ServerInfo {
            instance: uuid("instance")?,
            generation: uuid("generation")?,
            list_groups: body["list_groups"] == true,
            sync_receipts: body["sync_receipts"] == true,
        })
    }
    pub fn connect(&self, local: &mut Store, merge: bool) -> Result<()> {
        let id = self.check()?;
        local.bind(&self.url, id, merge)
    }
    fn verify(&self, local: &Store) -> Result<ServerInfo> {
        ensure!(
            local.get("server")?.as_deref() == Some(&self.url),
            "服务器地址与本地资料库不匹配"
        );
        let info = self.info()?;
        ensure!(
            local.get("instance")? == Some(info.instance.to_string()),
            "服务器标识已更改，未上传数据"
        );
        Ok(info)
    }
    pub fn sync(&self, local: &mut Store) -> Result<Value> {
        let info = self.verify(local)?;
        let restored = local.reconcile(info.generation)?;
        let mut uploaded = HashMap::new();
        let (mut sent, mut received) = (0, 0);
        'sync: loop {
            let exchange = local.next_exchange()?;
            // Older servers still accept ordinary edits. Never send a partial
            // group or silently acknowledge an operation they cannot read.
            ensure!(
                info.list_groups
                    || !exchange
                        .push
                        .iter()
                        .any(|event| event.kind == Entity::Group
                            || event.changes.contains_key("group")),
                "请先更新同步服务器以支持列表分组。改动已保存在本机。"
            );
            for event in &exchange.push {
                for (hash, size) in event.blobs() {
                    // Each reference has its own declaration, even if a
                    // different item has already uploaded the same bytes.
                    let matches = |length: u64| size.is_none_or(|n| n == length);
                    if let Some(&length) = uploaded.get(hash) {
                        if !matches(length) {
                            local.wait_for_blob(event.id, hash)?;
                            continue 'sync;
                        }
                        continue;
                    }
                    let Some(data) = local
                        .blob(hash)
                        .ok()
                        .filter(|data| matches(data.len() as u64))
                    else {
                        // Keep this operation pending. Reselect the batch so edits
                        // depending on a missing creation are deferred as well.
                        local.wait_for_blob(event.id, hash)?;
                        continue 'sync;
                    };
                    let length = data.len() as u64;
                    checked(
                        self.client
                            .put(format!("{}/v1/files/{}", self.url, hash))
                            .bearer_auth(&self.token)
                            .body(data)
                            .send()
                            .context(CONNECTION_ERROR)?,
                    )?;
                    uploaded.insert(hash.to_owned(), length);
                }
            }
            let count = exchange.push.len();
            let res = self
                .client
                .post(format!("{}/v1/sync", self.url))
                .bearer_auth(&self.token)
                .json(&exchange)
                .send()
                .context(CONNECTION_ERROR)?;
            let page: Page = serde_json::from_slice(&bytes(res, (BATCH + 1) * MAX_EVENT)?)?;
            // A page of the shared log is not proof that this batch was
            // committed. Only legacy servers can omit the explicit receipt.
            ensure!(
                !info.sync_receipts || count == 0 || page.accepted.is_some(),
                "无效的同步应答"
            );
            let more = page.more;
            sent += count;
            received += page.events.len();
            local.acknowledge(&exchange, page)?;
            if !more && count < BATCH && local.next_exchange()?.push.is_empty() {
                break;
            }
        }
        Ok(json!({"sent":sent,"received":received,"restored":restored,"waiting":local.waiting()?}))
    }
    pub fn download(&self, local: &Store, hash: &str) -> Result<()> {
        ensure!(valid_hash(hash), "无效的附件编号");
        self.verify(local)?;
        let response = self
            .client
            .get(format!("{}/v1/files/{}", self.url, hash))
            .bearer_auth(&self.token)
            .send()
            .context(CONNECTION_ERROR)?;
        local.save_blob(hash, &bytes(response, MAX_FILE)?)
    }
}
