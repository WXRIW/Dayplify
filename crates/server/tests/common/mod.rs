use anyhow::Result;
use dayplify_core::bridge::execute;
use dayplify_server::{app, initialize, registration};
use serde_json::{Value, json};
use std::path::Path;

pub struct TestServer {
    pub url: String,
    runtime: tokio::runtime::Runtime,
    server: tokio::task::JoinHandle<()>,
}
impl TestServer {
    pub fn start(dir: &Path) -> Result<Self> {
        Self::start_router(app(dir)?)
    }
    pub fn start_router(router: axum::Router) -> Result<Self> {
        let runtime = tokio::runtime::Runtime::new()?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let url = format!("http://{}", listener.local_addr()?);
        let server = runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
        Ok(Self {
            url,
            runtime,
            server,
        })
    }
    pub fn sign_in(&self, profiles: &Path, op: &str, username: &str) -> Result<Value> {
        execute(
            json!({"op":op,"root":profiles,"url":self.url,"username":username,
            "password":"temporary-test-password","language":"en"}),
        )
    }
}
impl Drop for TestServer {
    fn drop(&mut self) {
        self.server.abort();
        let _ = self.runtime.block_on(&mut self.server);
    }
}

pub fn provision(dir: &Path) -> Result<(TestServer, Value)> {
    initialize(dir)?;
    registration(dir, Some(true))?;
    let server = TestServer::start(dir)?;
    let session = server.sign_in(tempfile::tempdir()?.path(), "register", "Owner")?;
    Ok((server, session))
}
