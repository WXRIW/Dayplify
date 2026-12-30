//! Drop real loopback HTTP connections at deterministic points. Keep the
//! production router, clients, databases and attachment stores unchanged.
use anyhow::Result;
use axum::{
    http::{StatusCode, Uri},
    middleware::map_response,
    response::Response,
    serve::Listener,
};
use dayplify_core::{
    model::{BATCH, Entity::Task},
    store::Store,
    sync::{Remote, authenticate},
};
use serde_json::{Value, json};
use std::{
    fs, io,
    net::SocketAddr,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, ready},
};
use tempfile::tempdir;
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
};
use uuid::Uuid;

#[derive(Debug, Default, PartialEq)]
enum Cut {
    #[default]
    Off,
    Read(usize),
    Reply {
        number: usize,
        keep: usize,
    },
    Write(usize),
    Disconnected,
}

// Each test uses its own port and performs one HTTP operation at a time.
type Switch = Arc<Mutex<Cut>>;
struct Wire<T>(T, Switch);

impl Listener for Wire<TcpListener> {
    type Io = Wire<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (socket, address) = Listener::accept(&mut self.0).await;
        (Wire(socket, self.1.clone()), address)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.local_addr()
    }
}

impl AsyncRead for Wire<TcpStream> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let Wire(socket, switch) = self.get_mut();
        let mut cut = switch.lock().unwrap();
        let Cut::Read(left) = &mut *cut else {
            return Pin::new(socket).poll_read(cx, buf);
        };
        if *left == 0 {
            *cut = Cut::Disconnected;
            return Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()));
        }
        let limit = buf.remaining().min(*left);
        let mut part = ReadBuf::new(buf.initialize_unfilled_to(limit));
        ready!(Pin::new(socket).poll_read(cx, &mut part))?;
        let count = part.filled().len();
        buf.advance(count);
        *left -= count;
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Wire<TcpStream> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let Wire(socket, switch) = self.get_mut();
        let mut cut = switch.lock().unwrap();
        let Cut::Write(left) = &mut *cut else {
            return Pin::new(socket).poll_write(cx, bytes);
        };
        if *left == 0 {
            *cut = Cut::Disconnected;
            return Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()));
        }
        let count = ready!(Pin::new(socket).poll_write(cx, &bytes[..bytes.len().min(*left)]))?;
        *left -= count;
        Poll::Ready(Ok(count))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

struct Server {
    _runtime: Runtime,
    dir: PathBuf,
    url: String,
    switch: Switch,
}

impl Server {
    fn start(root: &Path) -> Result<Self> {
        let dir = root.join("server");
        dayplify_server::initialize(&dir)?;
        dayplify_server::registration(&dir, Some(true))?;
        let runtime = Runtime::new()?;
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0"))?;
        let url = format!("http://{}", listener.local_addr()?);
        let switch = Switch::default();
        let control = switch.clone();
        // Arm the write failure only after the real handler committed the
        // exchange. Ignore capability probes and successful PUTs (204).
        let app =
            dayplify_server::app(&dir)?.layer(map_response(move |uri: Uri, response: Response| {
                if response.status() == StatusCode::OK
                    && (matches!(uri.path(), "/v1/sync" | "/v1/tasks")
                        || uri.path().starts_with("/v1/files/"))
                {
                    let mut cut = control.lock().unwrap();
                    if let Cut::Reply { number, keep } = &mut *cut {
                        *number -= 1;
                        if *number == 0 {
                            *cut = Cut::Write(*keep);
                        }
                    }
                }
                std::future::ready(response)
            }));
        let listener = Wire(listener, switch.clone());
        runtime.spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok(Self {
            _runtime: runtime,
            dir,
            url,
            switch,
        })
    }

    fn account(&self, name: &str, register: bool) -> Result<Remote> {
        let login = authenticate(
            tempdir()?.path(),
            &self.url,
            name,
            "test-password",
            register,
        )?;
        Remote::new(&self.url, login["token"].as_str().unwrap())
    }

    fn workspace(&self, remote: &Remote) -> Result<PathBuf> {
        Ok(self.dir.join("users").join(remote.check()?.to_string()))
    }

    fn interrupt<T>(&self, cut: Cut, operation: impl FnOnce() -> Result<T>) {
        *self.switch.lock().unwrap() = cut;
        assert!(
            operation().is_err(),
            "interrupted request appeared successful"
        );
        assert_eq!(*self.switch.lock().unwrap(), Cut::Disconnected);
    }
}

fn add(store: &mut Store, index: usize) -> Result<Uuid> {
    store.edit(
        Task,
        None,
        serde_json::from_value(json!({"title":format!("Task {index}")}))?,
    )
}

fn event_count(store: &Store) -> Result<usize> {
    Ok(store
        .db
        .query_row("SELECT count(*) FROM events", [], |r| r.get(0))?)
}

fn file_count(dir: &Path) -> Result<usize> {
    Ok(fs::read_dir(dir.join("files"))?.count())
}

#[test]
fn web_creations_survive_a_lost_reply_without_duplicates() -> Result<()> {
    let root = tempdir()?;
    let server = Server::start(root.path())?;
    let owner = server.account("Owner", true)?;
    let hub = server.workspace(&owner)?;
    let http = reqwest::blocking::Client::builder().no_proxy().build()?;
    let url = format!("{}/v1/tasks", server.url);
    let login = |name: &str| -> Result<String> {
        let result: Value = http
            .post(format!("{url}/login"))
            .json(&json!({"username":name,"password":"test-password"}))
            .send()?
            .error_for_status()?
            .json()?;
        Ok(result["token"].as_str().unwrap().to_string())
    };
    let web = login("Owner")?;
    let post = |token: &str, body: &Value| http.post(&url).bearer_auth(token).json(body).send();
    for (index, kind) in ["task", "list", "group"].into_iter().enumerate() {
        let request_id = Uuid::new_v4();
        let body = json!({"kind":kind,"request_id":request_id,"changes":{"title":"Invoice"}});
        server.interrupt(Cut::Reply { number: 1, keep: 0 }, || Ok(post(&web, &body)?));
        let store = Store::open(&hub)?;
        assert_eq!(event_count(&store)?, index + 1);
        let item: String = store.db.query_row(
            "SELECT item FROM events WHERE id=?1",
            [request_id.to_string()],
            |row| row.get(0),
        )?;
        let retry: Value = post(&web, &body)?.error_for_status()?.json()?;
        assert_eq!(retry["id"], item);
        assert_eq!(event_count(&store)?, index + 1);
    }
    Ok(())
}

#[test]
fn interrupted_upload_and_download_never_publish_partial_files() -> Result<()> {
    let root = tempdir()?;
    let server = Server::start(root.path())?;
    let owner = server.account("Owner", true)?;
    let other = server.account("Other", true)?;
    let hub = server.workspace(&owner)?;
    let other_hub = server.workspace(&other)?;
    let profile = root.path().join("owner");
    let mut local = Store::open(&profile)?;
    owner.connect(&mut local, false)?;
    let task = add(&mut local, 1)?;
    let file = root.path().join("payload.bin");
    let bytes = vec![0x51; 256 * 1024];
    fs::write(&file, &bytes)?;
    let hash = local.attach(task, &file)?;
    let before = local.next_exchange()?;

    // This covers the small GET /v1/info and part of the subsequent PUT.
    server.interrupt(Cut::Read(32 * 1024), || owner.sync(&mut local));
    drop(local);
    assert_eq!(event_count(&Store::open(&hub)?)?, 0);
    assert_eq!(file_count(&hub)?, 0);
    let mut local = Store::open(&profile)?;
    assert!(other.sync(&mut local).is_err());
    assert_eq!(local.next_exchange()?.push, before.push);
    assert_eq!(local.next_exchange()?.after, 0);
    assert_eq!(event_count(&Store::open(&other_hub)?)?, 0);
    assert_eq!(file_count(&other_hub)?, 0);

    assert_eq!(owner.sync(&mut local)?["sent"], 2);
    assert_eq!(local.snapshot()?["pending"], 0);
    assert_eq!(event_count(&Store::open(&hub)?)?, 2);
    assert_eq!(file_count(&hub)?, 1);
    let peer_dir = root.path().join("peer");
    let mut peer = Store::open(&peer_dir)?;
    owner.connect(&mut peer, false)?;
    owner.sync(&mut peer)?;
    server.interrupt(
        Cut::Reply {
            number: 1,
            keep: 4096,
        },
        || owner.download(&peer, &hash),
    );
    assert_eq!(file_count(&peer_dir)?, 0);
    assert_eq!(peer.snapshot()?["cached"], json!([]));
    owner.download(&peer, &hash)?;
    assert_eq!(peer.blob(&hash)?, bytes);
    assert_eq!(file_count(&peer_dir)?, 1);
    let mut stranger = Store::open(root.path().join("other"))?;
    other.connect(&mut stranger, false)?;
    assert!(other.download(&stranger, &hash).is_err());
    Ok(())
}

#[test]
fn lost_commit_reply_replays_the_original_ids_once_after_relogin() -> Result<()> {
    let root = tempdir()?;
    let server = Server::start(root.path())?;
    let owner = server.account("Owner", true)?;
    let hub = server.workspace(&owner)?;
    let profile = root.path().join("owner");
    let mut local = Store::open(&profile)?;
    owner.connect(&mut local, false)?;
    let task = add(&mut local, 0)?;
    let file = root.path().join("receipt.txt");
    fs::write(&file, b"receipt")?;
    let hash = local.attach(task, &file)?;
    for i in 1..=BATCH {
        add(&mut local, i)?;
    }
    let first = local.next_exchange()?;
    server.interrupt(Cut::Reply { number: 1, keep: 0 }, || owner.sync(&mut local));
    drop(local);
    assert_eq!(event_count(&Store::open(&hub)?)?, BATCH);
    assert_eq!(Store::open(&hub)?.blob(&hash)?, b"receipt");
    owner.logout()?;

    let mut local = Store::open(&profile)?;
    assert!(owner.sync(&mut local).is_err());
    assert_eq!(local.next_exchange()?.push, first.push);
    assert_eq!(local.next_exchange()?.after, 0);
    assert_eq!(local.snapshot()?["pending"], BATCH + 2);
    local.edit(
        Task,
        Some(task),
        serde_json::from_value(json!({"notes":"edited offline"}))?,
    )?;
    let owner = server.account("Owner", false)?;
    assert_eq!(owner.sync(&mut local)?["sent"], BATCH + 3);
    assert_eq!(owner.sync(&mut local)?["sent"], 0);
    assert_eq!(local.snapshot()?["pending"], 0);
    assert_eq!(file_count(&hub)?, 1);
    let stored = Store::open(hub)?;
    assert_eq!(event_count(&stored)?, BATCH + 3);
    assert_eq!(stored.state()?.tasks.len(), BATCH + 1);
    assert_eq!(stored.snapshot()?["tasks"], local.snapshot()?["tasks"]);
    Ok(())
}

#[test]
fn truncated_second_page_resumes_at_the_last_complete_page() -> Result<()> {
    let root = tempdir()?;
    let server = Server::start(root.path())?;
    let owner = server.account("Owner", true)?;
    let mut source = Store::open(root.path().join("source"))?;
    owner.connect(&mut source, false)?;
    let mut ids = Vec::new();
    let total = 2 * BATCH + 5;
    for i in 0..total {
        ids.push(add(&mut source, i)?);
    }
    owner.sync(&mut source)?;
    let profile = root.path().join("receiving");
    let mut peer = Store::open(&profile)?;
    owner.connect(&mut peer, false)?;
    server.interrupt(
        Cut::Reply {
            number: 2,
            keep: 1024,
        },
        || owner.sync(&mut peer),
    );
    drop(peer);

    let mut peer = Store::open(&profile)?;
    assert_eq!(peer.next_exchange()?.after, BATCH as i64);
    assert_eq!(event_count(&peer)?, BATCH);
    let state = peer.state()?;
    assert!(ids[..BATCH].iter().all(|id| state.tasks.contains_key(id)));
    assert_eq!(peer.snapshot()?["pending"], 0);
    // Both replicas can still change between the failure and the retry.
    add(&mut source, total)?;
    owner.sync(&mut source)?;
    peer.edit(
        Task,
        Some(ids[0]),
        serde_json::from_value(json!({"star":true}))?,
    )?;
    let retry = owner.sync(&mut peer)?;
    assert_eq!(retry["received"], total + 2 - BATCH);
    assert_eq!(retry["sent"], 1);
    owner.sync(&mut source)?;
    assert_eq!(event_count(&peer)?, total + 2);
    assert_eq!(peer.state()?.tasks.len(), total + 1);
    assert_eq!(peer.snapshot()?["tasks"], source.snapshot()?["tasks"]);
    assert_eq!(owner.sync(&mut peer)?["received"], 0);
    Ok(())
}
