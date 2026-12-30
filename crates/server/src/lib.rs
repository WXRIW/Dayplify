//! Dayplify sync server, optional web administration and offline backups.
mod accounts;
mod api;
pub mod backup;

pub use accounts::{initialize, registration};
pub use api::{Limits, app, app_with_admin, configured_app};

use anyhow::{Context, Result};
use std::{fs::File, path::Path};

pub const SERVICE_NAME: &str = "DayplifySync";

fn exclusive(path: &Path) -> Result<File> {
    backup::ensure_live_directory(path)?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.join("server.lock"))?;
    file.try_lock().context("数据目录正在被另一实例占用")?;
    Ok(file)
}
