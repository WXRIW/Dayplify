use super::Config;
use anyhow::Result;
use dayplify_server::SERVICE_NAME;
use std::{ffi::OsString, sync::OnceLock, time::Duration};
use windows_service::{
    define_windows_service,
    service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
};

static CONFIG: OnceLock<Config> = OnceLock::new();
define_windows_service!(service_main, run);
pub fn start(config: Config) -> Result<()> {
    CONFIG
        .set(config)
        .map_err(|_| anyhow::anyhow!("服务已启动"))?;
    service_dispatcher::start(SERVICE_NAME, service_main)?;
    Ok(())
}
fn run(_: Vec<OsString>) {
    let (tx, mut rx) = tokio::sync::watch::channel(false);
    let Ok(handle) =
        service_control_handler::register(SERVICE_NAME, move |control| match control {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = tx.send(true);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        })
    else {
        return;
    };
    let report = |state, code| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        })
    };
    let shutdown_handle = handle;
    let outcome = super::serve(
        CONFIG.get().unwrap(),
        || {
            report(ServiceState::Running, 0)?;
            Ok(())
        },
        async move {
            let _ = rx.changed().await;
            let _ = shutdown_handle.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS,
                current_state: ServiceState::StopPending,
                controls_accepted: ServiceControlAccept::empty(),
                exit_code: ServiceExitCode::Win32(0),
                checkpoint: 1,
                wait_hint: Duration::from_secs(10),
                process_id: None,
            });
        },
    );
    let _ = report(ServiceState::Stopped, if outcome.is_ok() { 0 } else { 1 });
}
