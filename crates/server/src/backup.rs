//! Offline server snapshots. A new destination becomes visible only after all
//! references and hashes have been checked. Never replace a running installation.
use crate::{accounts, exclusive};
use anyhow::{Context, Result, ensure};
use dayplify_core::{
    model::{Event, MAX_FILE},
    store::{Store, put_setting},
};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MANIFEST: &str = "manifest.json";

// A snapshot has the same accounts.db and users/ layout as a live server.
// Opening it in place would invalidate checksums and skip the generation reset.
pub(crate) fn ensure_live_directory(dir: &Path) -> Result<()> {
    ensure!(
        !dir.join(MANIFEST).try_exists()?,
        "请先使用 restore 将备份快照恢复到新目录"
    );
    Ok(())
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Manifest {
    version: u32,
    accounts_sha256: String,
    workspaces: Vec<Workspace>,
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Workspace {
    instance: Uuid,
    events: usize,
    files: usize,
    database_sha256: String,
}
fn checksum(path: &Path) -> Result<String> {
    ensure!(path.symlink_metadata()?.is_file(), "仅支持普通文件");
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
fn staging(dst: &Path) -> Result<tempfile::TempDir> {
    ensure!(!dst.try_exists()?, "目标目录已存在，请指定新路径");
    let absolute = std::path::absolute(dst)?;
    let parent = absolute.parent().context("无效的目标位置")?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    Ok(builder.prefix(".dayplify-").tempdir_in(parent)?)
}

// fs::copy inherits the read-only bit from archived files. Copy only the
// contents so SQLite and future attachment repairs can write the new files.
fn copy_contents(source: &Path, output: &Path) -> Result<()> {
    ensure!(source.symlink_metadata()?.is_file(), "仅支持普通文件");
    let mut dst = File::create_new(output)?;
    io::copy(&mut File::open(source)?, &mut dst)?;
    dst.sync_all()?;
    Ok(())
}
fn database(dir: &Path) -> PathBuf {
    dir.join("dayplify.db")
}
fn check_sync_schema(db: &Connection) -> Result<()> {
    // Prepare, never execute, on the read-only copy. Both event retries and
    // replacing the generation on restore depend on these unique keys.
    db.prepare(
        "INSERT INTO events(id,item,ms,body,synced) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO NOTHING",
    )
    .context("数据库完整性检查未通过")?;
    db.prepare("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO NOTHING")
        .context("数据库完整性检查未通过")?;

    // The sync insert omits seq. It must alias the rowid so SQLite assigns
    // a cursor even on a rebuilt table whose existing numbers all look valid.
    // A primary key backed by a separate index does not alias the rowid.
    let assigns_cursor: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('events')
                        WHERE name='seq' COLLATE NOCASE AND type='INTEGER' COLLATE NOCASE AND pk=1)
            AND NOT EXISTS (SELECT 1 FROM pragma_index_list('events') WHERE origin='pk')",
        [],
        |r| r.get(0),
    )?;
    ensure!(assigns_cursor, "数据库完整性检查未通过");
    Ok(())
}
fn inspect_and_copy_files(source: &Path, output: &Path, expected: Uuid) -> Result<Workspace> {
    let db_file = database(output);
    let db = Connection::open_with_flags(&db_file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let check: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    ensure!(check == "ok", "数据库完整性检查未通过");
    check_sync_schema(&db)?;
    let meta = |key: &str| {
        db.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| {
            r.get::<_, String>(0)
        })
    };
    let id: Uuid = meta("identity")?.parse()?;
    ensure!(id == expected, "服务端配置无效");
    let mut hashes = BTreeMap::new();
    let mut events = 0;
    {
        // Sync starts after zero. Retries can leave gaps, but every event
        // must advance the cursor and match its serialized replay payload.
        let mut cursor = 0;
        let mut q = db.prepare("SELECT id,item,ms,body,seq FROM events ORDER BY seq")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let event: Event = serde_json::from_str(&row.get::<_, String>(3)?)?;
            event.validate()?;
            let seq = row.get::<_, i64>(4)?;
            ensure!(
                seq > cursor
                    && row.get::<_, String>(0)? == event.id.to_string()
                    && row.get::<_, String>(1)? == event.item.to_string()
                    && row.get::<_, i64>(2)? == event.ms,
                "数据库完整性检查未通过"
            );
            cursor = seq;
            for (hash, size) in event.blobs() {
                // Graph source chunks have no size. A later file reference
                // can supply one, and all declarations must agree.
                let known = hashes.entry(hash.to_owned()).or_insert(size);
                if size.is_some() {
                    ensure!(known.is_none() || *known == size, "无效的附件文件");
                    *known = size;
                }
            }
            events += 1;
        }
    }
    drop(db);
    let output_files = output.join("files");
    fs::create_dir(&output_files)?;
    for (hash, size) in &hashes {
        let src = source.join("files").join(hash);
        let file = src.symlink_metadata().context("快照缺少附件原件")?;
        ensure!(
            file.is_file()
                && file.len() <= MAX_FILE as u64
                && size.is_none_or(|expected| expected == file.len()),
            "无效的附件文件"
        );
        let dst = output_files.join(hash);
        copy_contents(&src, &dst)?;
        ensure!(checksum(&dst)? == *hash, "备份附件校验失败");
    }
    Ok(Workspace {
        instance: id,
        events,
        files: hashes.len(),
        database_sha256: checksum(&db_file)?,
    })
}
fn snapshot(src: &Path, dst: &Path) -> Result<()> {
    let db = Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.execute("VACUUM INTO ?1", [dst.to_str().context("无效的备份路径")?])?;
    Ok(())
}

fn account_ids(dir: &Path) -> Result<Vec<Uuid>> {
    let mut db = accounts::open(dir)?;
    accounts::enabled(&db).context("服务端配置无效")?;
    let check: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    ensure!(check == "ok", "数据库完整性检查未通过");
    let probe = db.transaction()?;
    accounts::migrate_in(&probe)?;
    probe.rollback()?;
    let mut query = db.prepare("SELECT id FROM accounts ORDER BY id")?;
    let mut ids = Vec::new();
    for row in query.query_map([], |r| r.get::<_, String>(0))? {
        ids.push(row?.parse()?);
    }
    Ok(ids)
}

pub fn create(dir: &Path, target: &Path) -> Result<()> {
    let _lock = exclusive(dir)?;
    let temp = staging(target)?;
    let index = temp.path().join(accounts::DB);
    snapshot(&dir.join(accounts::DB), &index)?;
    // Never revive a signed-out session or reopen registration on recovery.
    accounts::open(temp.path())?.execute_batch(
        "DELETE FROM sessions; UPDATE accounts SET failures=0, retry_at=0;
         UPDATE config SET registration=0; VACUUM;",
    )?;
    let mut workspaces = Vec::new();
    for id in account_ids(temp.path())? {
        let source = accounts::workspace(dir, id);
        let output = accounts::workspace(temp.path(), id);
        fs::create_dir_all(&output)?;
        snapshot(&database(&source), &database(&output))?;
        workspaces.push(inspect_and_copy_files(&source, &output, id)?);
    }
    let manifest = Manifest {
        version: 2,
        accounts_sha256: checksum(&index)?,
        workspaces,
    };
    fs::write(
        temp.path().join(MANIFEST),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    fs::rename(temp.path(), target)?;
    Ok(())
}
pub fn restore(source: &Path, target: &Path) -> Result<()> {
    let manifest: Manifest = serde_json::from_slice(&fs::read(source.join(MANIFEST))?)?;
    ensure!(manifest.version == 2, "不支持的备份版本");
    let temp = staging(target)?;
    let index = temp.path().join(accounts::DB);
    copy_contents(&source.join(accounts::DB), &index)?;
    ensure!(
        checksum(&index)? == manifest.accounts_sha256,
        "备份数据库校验失败"
    );
    let ids = account_ids(temp.path())?;
    ensure!(ids.len() == manifest.workspaces.len(), "备份清单不符");
    accounts::open(temp.path())?
        .execute_batch("DELETE FROM sessions; UPDATE config SET registration=0;")?;
    for (id, expected) in ids.into_iter().zip(manifest.workspaces) {
        ensure!(id == expected.instance, "备份清单不符");
        let src = accounts::workspace(source, id);
        let output = accounts::workspace(temp.path(), id);
        fs::create_dir_all(&output)?;
        let db_path = database(&output);
        copy_contents(&database(&src), &db_path)?;
        ensure!(
            checksum(&db_path)? == expected.database_sha256,
            "备份数据库校验失败"
        );
        ensure!(
            inspect_and_copy_files(&src, &output, id)? == expected,
            "备份清单不符"
        );
        let db = Store::open(&output)?;
        let generation = Uuid::new_v4();
        put_setting(&db.db, "generation", &generation.to_string())?;
        ensure!(db.generation()? == generation, "数据库完整性检查未通过");
    }
    fs::rename(temp.path(), target)?;
    Ok(())
}
