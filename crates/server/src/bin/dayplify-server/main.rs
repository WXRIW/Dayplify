use anyhow::{Context, Result, bail, ensure};
use std::{
    env, fs,
    future::Future,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
};

mod language;
#[cfg(windows)]
mod service;

struct Config {
    dir: PathBuf,
    address: SocketAddr,
}

fn admin_token() -> Result<Option<String>> {
    match (
        env::var_os("DAYPLIFY_ADMIN_TOKEN"),
        env::var_os("DAYPLIFY_ADMIN_TOKEN_FILE"),
    ) {
        (None, None) => Ok(None),
        (Some(_), Some(_)) => {
            bail!("请只设置 DAYPLIFY_ADMIN_TOKEN 或 DAYPLIFY_ADMIN_TOKEN_FILE 其中一项")
        }
        (Some(value), None) => Ok(Some(
            value
                .into_string()
                .map_err(|_| anyhow::anyhow!("管理令牌编码无效"))?,
        )),
        (None, Some(path)) => {
            let mut value =
                fs::read_to_string(path).context("无法读取 DAYPLIFY_ADMIN_TOKEN_FILE")?;
            if value.ends_with('\n') {
                value.pop();
                if value.ends_with('\r') {
                    value.pop();
                }
            }
            Ok(Some(value))
        }
    }
}

fn limits() -> Result<dayplify_server::Limits> {
    fn value<T: std::str::FromStr>(name: &str) -> Result<Option<T>> {
        env::var_os(name)
            .map(|s| {
                s.to_str()
                    .and_then(|v| v.parse().ok())
                    .with_context(|| format!("{name} 的值无效。"))
            })
            .transpose()
    }
    let defaults = dayplify_server::Limits::default();
    Ok(dayplify_server::Limits {
        max_accounts: value("DAYPLIFY_MAX_ACCOUNTS")?,
        password_workers: value("DAYPLIFY_PASSWORD_WORKERS")?.unwrap_or(defaults.password_workers),
        transfer_workers: value("DAYPLIFY_TRANSFER_WORKERS")?.unwrap_or(defaults.transfer_workers),
    })
}

fn serve(
    config: &Config,
    ready: impl FnOnce() -> Result<()>,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<()> {
    let metrics = env::var_os("DAYPLIFY_METRICS_TOKEN")
        .map(|v| {
            v.into_string()
                .map_err(|_| anyhow::anyhow!("DAYPLIFY_METRICS_TOKEN 的值无效。"))
        })
        .transpose()?;
    let routes = dayplify_server::configured_app(
        &config.dir,
        admin_token()?.as_deref(),
        metrics.as_deref(),
        limits()?,
    )?;
    drop(metrics);
    tokio::runtime::Runtime::new()?.block_on(async {
        let listener = tokio::net::TcpListener::bind(config.address).await?;
        ready()?;
        axum::serve(listener, routes)
            .with_graceful_shutdown(stop)
            .await?;
        Ok(())
    })
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        // Docker sends SIGTERM to PID 1 on stop. Drain active sync requests
        // through the same graceful shutdown path as an interactive Ctrl+C.
        let mut terminate = signal(SignalKind::terminate()).expect("SIGTERM");
        tokio::select! {
            _ = terminate.recv() => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

fn main() -> std::process::ExitCode {
    let zh = language::chinese();
    if let Err(error) = run(zh) {
        if zh {
            eprintln!("错误：{error:#}");
        } else {
            let parts: Vec<_> = error
                .chain()
                .map(|cause| language::english(&cause.to_string()).into_owned())
                .collect();
            eprintln!("Error: {}", parts.join(": "));
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn run(zh: bool) -> Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(cmd) = args.next() else {
        language::print_help(zh);
        return Ok(());
    };
    let dir = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("需要指定数据目录"))?,
    );
    if cmd == "init" {
        ensure!(args.next().is_none(), "参数错误");
        dayplify_server::initialize(&dir)?;
        println!(
            "{}",
            if zh {
                "已初始化多用户服务，注册默认关闭。运行 dayplify-server registration <数据目录> open 开放注册。"
            } else {
                "Server initialized with registration closed. Run dayplify-server registration <data-directory> open to enable it."
            }
        );
        return Ok(());
    }
    if cmd == "registration" {
        let value = match args.next() {
            None => None,
            Some(v) if v == "status" => None,
            Some(v) if v == "open" => Some(true),
            Some(v) if v == "closed" => Some(false),
            _ => bail!("参数错误"),
        };
        ensure!(args.next().is_none(), "参数错误");
        let open = dayplify_server::registration(&dir, value)?;
        println!(
            "{}",
            match (zh, open) {
                (true, true) => "注册已开放",
                (true, false) => "注册已关闭",
                (false, true) => "Registration is open",
                (false, false) => "Registration is closed",
            }
        );
        return Ok(());
    }
    if cmd == "backup" || cmd == "restore" {
        let dest = PathBuf::from(
            args.next()
                .ok_or_else(|| anyhow::anyhow!("需要指定一个新的目标目录"))?,
        );
        ensure!(args.next().is_none(), "参数错误");
        if cmd == "backup" {
            dayplify_server::backup::create(&dir, &dest)?;
        } else {
            dayplify_server::backup::restore(&dir, &dest)?;
        }
        println!(
            "{} {}",
            if zh { "已验证" } else { "Verified:" },
            dest.display()
        );
        return Ok(());
    }
    let port = match args.next() {
        Some(arg) => arg
            .to_string_lossy()
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 0)
            .context("端口必须为 1 至 65535。")?,
        None => 45821,
    };
    ensure!(args.next().is_none(), "参数错误");
    let ip = match env::var_os("DAYPLIFY_BIND") {
        Some(value) => value
            .to_string_lossy()
            .parse::<IpAddr>()
            .context("DAYPLIFY_BIND 必须是 IP 地址")?,
        None => Ipv4Addr::LOCALHOST.into(),
    };
    let address = SocketAddr::new(ip, port);
    let config = Config { dir, address };
    match cmd.to_str() {
        Some("serve") => serve(
            &config,
            || {
                if zh {
                    println!("Dayplify Sync 正在监听 http://{address}（按 Ctrl+C 停止）");
                } else {
                    println!("Dayplify Sync is listening on http://{address} (Ctrl+C to stop)");
                }
                Ok(())
            },
            shutdown(),
        ),
        #[cfg(windows)]
        Some("service") => {
            ensure!(config.dir.is_absolute(), "Windows 服务需要绝对路径");
            service::start(config)
        }
        _ => bail!(language::available_commands(zh)),
    }
}
