//! Optional Prometheus endpoint, with a separate, read-only bearer credential.
use super::{HttpResult, Server, admin, blocking, internal};
use crate::accounts;
use anyhow::{Result, ensure};
use axum::{
    Router,
    extract::{Request, State},
    http::header,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use sha2::{Digest, Sha256};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering::Relaxed},
};

#[derive(Default)]
pub(super) struct Metrics {
    requests: AtomicU64,
    limited: AtomicU64,
    errors: AtomicU64,
}

pub(super) async fn observe(
    State(server): State<Arc<Server>>,
    request: Request,
    next: Next,
) -> Response {
    let response = next.run(request).await;
    let m = &server.metrics;
    m.requests.fetch_add(1, Relaxed);
    if response.status().as_u16() == 429 {
        m.limited.fetch_add(1, Relaxed);
    } else if response.status().is_server_error() {
        m.errors.fetch_add(1, Relaxed);
    }
    response
}

pub(super) fn routes(token: &str) -> Result<Router<Arc<Server>>> {
    ensure!(
        (32..=256).contains(&token.len())
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b)),
        "DAYPLIFY_METRICS_TOKEN 的值无效。"
    );
    let expected: [u8; 32] = Sha256::digest(token).into();
    Ok(Router::new()
        .route("/metrics", get(scrape))
        .route_layer(middleware::from_fn_with_state(expected, admin::authorize)))
}

async fn scrape(State(server): State<Arc<Server>>) -> HttpResult<Response> {
    blocking(move || {
        let db = accounts::open(&server.dir).map_err(internal)?;
        let (accounts, sessions): (u64,u64) = db.query_row(
            "SELECT (SELECT count(*) FROM accounts), (SELECT count(*) FROM sessions WHERE expires>unixepoch())",
            [],|r| Ok((r.get(0)?,r.get(1)?)),
        ).map_err(internal)?;
        let m = &server.metrics;
        let mut text = String::new();
        for (name,kind,value) in [
            ("http_requests_total","counter",m.requests.load(Relaxed)),
            ("http_429_total","counter",m.limited.load(Relaxed)),
            ("http_5xx_total","counter",m.errors.load(Relaxed)),
            ("accounts","gauge",accounts),
            ("active_sessions","gauge",sessions),
            ("password_workers_busy","gauge",(server.limits.password_workers-server.hashing.available_permits()) as u64),
            ("transfer_workers_busy","gauge",(server.limits.transfer_workers-server.transfers.available_permits()) as u64),
        ] {
            text.push_str(&format!("# TYPE dayplify_{name} {kind}\ndayplify_{name} {value}\n"));
        }
        Ok(([(header::CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")],text).into_response())
    }).await
}
