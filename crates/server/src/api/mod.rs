//! HTTP routes and shared state for one server data directory.
mod admin;
mod auth;
mod metrics;
mod personal;
mod session;
mod tasks;
mod workspace;

use crate::{accounts, exclusive};
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::{DefaultBodyLimit, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
};
use dayplify_core::model::MAX_FILE;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

struct Server {
    dir: PathBuf,
    hashing: Arc<Semaphore>,
    transfers: Arc<Semaphore>,
    limits: Limits,
    metrics: metrics::Metrics,
    _lock: File,
}

#[derive(Clone, Copy)]
pub struct Limits {
    pub max_accounts: Option<u32>,
    pub password_workers: usize,
    pub transfer_workers: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_accounts: None,
            password_workers: 4,
            transfer_workers: 8,
        }
    }
}

type HttpResult<T> = Result<T, StatusCode>;

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> HttpResult<T> + Send + 'static,
) -> HttpResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

fn internal<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

async fn health(State(server): State<Arc<Server>>) -> HttpResult<&'static str> {
    blocking(move || {
        accounts::registration(&server.dir, None).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        Ok("ok")
    })
    .await
}

pub fn app(dir: &Path) -> Result<Router> {
    configured_app(dir, None, None, Limits::default())
}

/// Enable the web UI and its API with a dedicated administrator bearer token.
pub fn app_with_admin(dir: &Path, token: &str) -> Result<Router> {
    configured_app(dir, Some(token), None, Limits::default())
}

type TransferPermit = Arc<OwnedSemaphorePermit>;

struct TransferBody {
    bytes: Bytes,
    _permit: TransferPermit,
}

impl AsRef<[u8]> for TransferBody {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

async fn limit_transfers(
    State(server): State<Arc<Server>>,
    mut request: Request,
    next: Next,
) -> HttpResult<Response> {
    let permit = server
        .transfers
        .clone()
        .try_acquire_owned()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    // A cancelled request does not stop its blocking worker. The session
    // carries a second reference into that worker until it actually exits.
    let permit = Arc::new(permit);
    request.extensions_mut().insert(permit.clone());
    let response = next.run(request).await;
    if response.status() != StatusCode::OK {
        return Ok(response);
    }
    // All transfer handlers return one in-memory frame (JSON or a blob).
    // Tie the permit to its bytes so a slow download still counts against
    // the limit after the handler returns its response headers.
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.map_err(internal)?;
    let guarded = Bytes::from_owner(TransferBody {
        bytes,
        _permit: permit,
    });
    Ok(Response::from_parts(parts, Body::from(guarded)))
}

pub fn configured_app(
    dir: &Path,
    admin_token: Option<&str>,
    metrics_token: Option<&str>,
    limits: Limits,
) -> Result<Router> {
    ensure!(
        (1..=64).contains(&limits.password_workers),
        "DAYPLIFY_PASSWORD_WORKERS 的值必须为 1 至 64。"
    );
    ensure!(
        (1..=256).contains(&limits.transfer_workers),
        "DAYPLIFY_TRANSFER_WORKERS 的值必须为 1 至 256。"
    );
    ensure!(
        limits.max_accounts != Some(0),
        "DAYPLIFY_MAX_ACCOUNTS 的值必须大于 0。"
    );
    ensure!(
        admin_token.is_none() || admin_token != metrics_token,
        "管理员令牌和监控令牌不能相同。"
    );
    let admin_routes = admin_token
        .map(admin::routes)
        .transpose()?
        .unwrap_or_default();
    let monitoring = metrics_token
        .map(metrics::routes)
        .transpose()?
        .unwrap_or_default();
    ensure!(
        dir.join(accounts::DB).is_file(),
        "未找到服务端数据库，请先运行 init 并指定正确的数据目录"
    );
    let lock = exclusive(dir)?;
    let mut db = accounts::open(dir)?;
    accounts::enabled(&db)?;
    accounts::migrate(&mut db)?;
    let server = Arc::new(Server {
        dir: dir.to_owned(),
        hashing: Arc::new(Semaphore::new(limits.password_workers)),
        transfers: Arc::new(Semaphore::new(limits.transfer_workers)),
        limits,
        metrics: metrics::Metrics::default(),
        _lock: lock,
    });
    let auth_routes = Router::new()
        .route("/v1/register", post(auth::register))
        .route("/v1/login", post(auth::login))
        .route("/v1/logout", post(session::logout))
        .layer(DefaultBodyLimit::max(4096));
    Ok(Router::new()
        .route("/v1/sync", post(workspace::exchange))
        .route(
            "/v1/files/{hash}",
            get(workspace::download).put(workspace::upload),
        )
        .layer(DefaultBodyLimit::max(MAX_FILE))
        .route_layer(middleware::from_fn_with_state(
            server.clone(),
            limit_transfers,
        ))
        .route("/healthz", get(health))
        .route("/v1/info", get(workspace::info))
        .merge(auth_routes)
        .merge(personal::routes())
        .merge(tasks::routes(server.clone()))
        .merge(admin_routes)
        .layer(middleware::from_fn_with_state(
            server.clone(),
            metrics::observe,
        ))
        .merge(monitoring)
        // These URLs are shared by all accounts behind the reverse proxy.
        .layer(middleware::map_response(
            |mut response: Response| async move {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
                response
            },
        ))
        .with_state(server))
}
