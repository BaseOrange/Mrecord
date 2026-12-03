//! 数据库全量备份与恢复（MR-03）
//!
//! 只面向管理员：备份文件就是完整的 `data.db`，包含所有用户数据与系统密钥，
//! 普通用户不应拿到。恢复采用「上传 → 校验 → 写入待恢复文件 → 重启时替换」的流程，
//! 避免在连接池持有数据库时直接覆盖文件。
//!
//! 备份使用 SQLite `VACUUM INTO`：在 WAL 模式下也能得到一致、紧凑的单文件快照。

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, anyhow};
use chrono::Local;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use tokio::{fs, io::AsyncReadExt};
use uuid::Uuid;

use crate::{db, migration};

/// 待恢复文件后缀：`data.db.restore`。
const PENDING_SUFFIX: &str = ".restore";

/// 备份目录默认值（相对工作目录）。
const DEFAULT_BACKUP_DIR: &str = "backups";

/// 自动备份保留份数默认值。
const DEFAULT_RETENTION: usize = 7;

/// 备份文件信息，供管理后台列表展示。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileInfo {
    pub filename: String,
    pub size: u64,
    pub modified_at: String,
    /// `auto` 定时备份，`pre-restore` 恢复前自动备份
    pub kind: String,
}

/// 备份目录，可用 `MRECORD_BACKUP_DIR` 覆盖。
pub fn backup_dir() -> PathBuf {
    std::env::var_os("MRECORD_BACKUP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BACKUP_DIR))
}

/// 自动备份保留份数，可用 `MRECORD_BACKUP_RETENTION` 覆盖（最小 1）。
pub fn retention() -> usize {
    std::env::var("MRECORD_BACKUP_RETENTION")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_RETENTION)
}

/// 待恢复文件路径：与数据库同目录，保证 rename 不跨文件系统。
pub fn pending_restore_path() -> PathBuf {
    let db_path = db::database_path();
    let filename = db_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data.db");
    db_path.with_file_name(format!("{filename}{PENDING_SUFFIX}"))
}

/// 生成备份文件名，例如 `mrecord-20261203-020000-v2.2.1.db`。
fn backup_filename(prefix: &str) -> String {
    format!(
        "{prefix}-{}-v{}.db",
        Local::now().format("%Y%m%d-%H%M%S"),
        env!("CARGO_PKG_VERSION")
    )
}

/// 在指定目录生成一个不重名的备份文件名。
fn unique_backup_path(dir: &Path, prefix: &str) -> PathBuf {
    let mut path = dir.join(backup_filename(prefix));
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("backup")
        .to_string();
    let mut index = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{index}.db"));
        index += 1;
    }
    path
}

/// 用 `VACUUM INTO` 把当前连接的数据快照写入指定文件。
async fn vacuum_into(conn: &DatabaseConnection, path: &Path) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .await
            .with_context(|| format!("创建备份目录失败: {}", parent.display()))?;
    }
    if path.exists() {
        fs::remove_file(path)
            .await
            .with_context(|| format!("删除旧备份文件失败: {}", path.display()))?;
    }

    let escaped = path.to_string_lossy().replace('\'', "''");
    conn.execute_unprepared(&format!("VACUUM INTO '{escaped}'"))
        .await
        .with_context(|| format!("生成数据库快照失败: {}", path.display()))?;

    Ok(())
}

/// 在备份目录生成一份指定前缀的备份。
pub async fn create_backup(conn: &DatabaseConnection, prefix: &str) -> anyhow::Result<PathBuf> {
    let dir = backup_dir();
    let path = unique_backup_path(&dir, prefix);
    vacuum_into(conn, &path).await?;
    Ok(path)
}

/// 建议给用户下载的文件名。
pub fn suggested_filename() -> String {
    backup_filename("mrecord")
}

/// 在备份目录生成一份自动备份，并按保留份数清理旧文件。
pub async fn create_auto_backup(conn: &DatabaseConnection) -> anyhow::Result<PathBuf> {
    let path = create_backup(conn, "mrecord").await?;
    prune_old_backups(&backup_dir(), retention()).await?;
    Ok(path)
}

/// 删除超过保留份数的自动备份（只处理 `mrecord-*.db`，不碰恢复前快照）。
async fn prune_old_backups(dir: &Path, keep: usize) -> anyhow::Result<()> {
    let mut entries = Vec::new();
    let mut reader = fs::read_dir(dir).await?;
    while let Some(entry) = reader.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("mrecord-") && name.ends_with(".db") {
            let modified = entry
                .metadata()
                .await
                .ok()
                .and_then(|meta| meta.modified().ok());
            entries.push((modified, entry.path()));
        }
    }

    entries.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    for (_, path) in entries.into_iter().skip(keep) {
        let _ = fs::remove_file(&path).await;
    }
    Ok(())
}

/// 列出备份目录中的备份文件（按修改时间倒序）。
pub async fn list_backup_files() -> anyhow::Result<Vec<BackupFileInfo>> {
    let dir = backup_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    let mut reader = fs::read_dir(&dir).await?;
    while let Some(entry) = reader.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".db") {
            continue;
        }
        let metadata = entry.metadata().await?;
        if !metadata.is_file() {
            continue;
        }
        let kind = if name.starts_with("pre-restore-") {
            "pre-restore"
        } else {
            "auto"
        };
        files.push(BackupFileInfo {
            filename: name,
            size: metadata.len(),
            modified_at: metadata
                .modified()
                .ok()
                .map(|time| {
                    let datetime: chrono::DateTime<Local> = time.into();
                    datetime.format("%Y-%m-%d %H:%M:%S").to_string()
                })
                .unwrap_or_default(),
            kind: kind.to_string(),
        });
    }

    files.sort_by(|left, right| right.modified_at.cmp(&left.modified_at));
    Ok(files)
}

/// 把文件名解析为备份目录下的安全路径，拒绝路径穿越。
pub fn resolve_backup_file(filename: &str) -> Result<PathBuf, String> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
        || !filename.ends_with(".db")
    {
        return Err("备份文件名不合法".to_string());
    }

    let path = backup_dir().join(filename);
    if !path.is_file() {
        return Err("备份文件不存在".to_string());
    }
    Ok(path)
}

/// 校验 SQLite 文件是否可作为 Mrecord 备份恢复。
///
/// 校验顺序：文件头 → `PRAGMA integrity_check` → 必需业务表 → schema 版本与迁移校验和。
/// 返回备份中的 schema 版本。
pub async fn validate_backup_file(path: &Path) -> Result<i64, String> {
    let metadata = fs::metadata(path)
        .await
        .map_err(|err| format!("读取备份文件失败: {err}"))?;
    if metadata.len() < 512 {
        return Err("备份文件过小，不是有效的 SQLite 数据库".to_string());
    }

    let mut header = [0u8; 16];
    let mut file = fs::File::open(path)
        .await
        .map_err(|err| format!("读取备份文件失败: {err}"))?;
    file.read_exact(&mut header)
        .await
        .map_err(|_| "备份文件过小，不是有效的 SQLite 数据库".to_string())?;
    if &header != b"SQLite format 3\0" {
        return Err("备份文件不是 SQLite 数据库".to_string());
    }

    let url = format!("sqlite://{}?mode=rw", path.display());
    let conn = Database::connect(&url)
        .await
        .map_err(|err| format!("打开备份文件失败: {err}"))?;

    let result = validate_backup_connection(&conn).await;

    let _ = conn.close().await;
    for suffix in ["-wal", "-shm"] {
        let sidecar = format!("{}{suffix}", path.display());
        let _ = fs::remove_file(sidecar).await;
    }

    result
}

async fn validate_backup_connection(conn: &DatabaseConnection) -> Result<i64, String> {
    let integrity = conn
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA integrity_check",
        ))
        .await
        .map_err(|err| format!("数据库完整性检查失败: {err}"))?;
    let ok = integrity.len() == 1
        && integrity[0]
            .try_get::<String>("", "integrity_check")
            .map(|value| value == "ok")
            .unwrap_or(false);
    if !ok {
        return Err("数据库完整性检查未通过，文件可能已损坏".to_string());
    }

    const REQUIRED_TABLES: [&str; 8] = [
        "FIN_BOOK",
        "FIN_MONTH_RECORD",
        "FIN_MONTH_ITEM_RECORD",
        "FIN_TEMPLATE_ITEM",
        "SYS_USER",
        "SYS_CONFIG",
        "SYS_SCHEMA_VERSION",
        "SYS_SCHEMA_MIGRATION",
    ];
    let rows = conn
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table'",
        ))
        .await
        .map_err(|err| format!("读取备份表结构失败: {err}"))?;
    let tables: HashSet<String> = rows
        .iter()
        .filter_map(|row| row.try_get::<String>("", "name").ok())
        .collect();
    let missing: Vec<&str> = REQUIRED_TABLES
        .iter()
        .copied()
        .filter(|table| !tables.contains(*table))
        .collect();
    if !missing.is_empty() {
        return Err(format!("备份缺少必需数据表: {}", missing.join(", ")));
    }

    migration::validate_backup(conn)
        .await
        .map_err(|err| format!("备份 schema 校验失败: {err}"))
}

/// 把上传内容暂存为与数据库同目录的临时文件（保证后续 rename 原子且同文件系统）。
pub async fn stage_restore_upload(bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let db_path = db::database_path();
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).await?;
    }
    let path = db_path.with_file_name(format!(".restore-upload-{}.tmp", Uuid::new_v4().simple()));
    fs::write(&path, bytes)
        .await
        .with_context(|| format!("保存上传文件失败: {}", path.display()))?;
    Ok(path)
}

/// 删除暂存的上传文件及其 SQLite 附属文件。
pub async fn discard_staged(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{suffix}", path.display())).await;
    }
}

/// 把已校验的暂存文件提交为「待恢复文件」，下次启动时生效。
pub async fn commit_staged_restore(staged: &Path) -> anyhow::Result<()> {
    let pending = pending_restore_path();
    discard_staged(&pending).await;
    fs::rename(staged, &pending)
        .await
        .with_context(|| format!("提交待恢复文件失败: {}", pending.display()))?;
    Ok(())
}

/// 把待恢复文件应用到数据库文件。
///
/// 必须在打开数据库连接之前调用。校验失败时把待恢复文件改名为 `.invalid` 并保留原库，
/// 避免一次坏上传让应用无法启动。
pub async fn apply_pending_restore() -> anyhow::Result<bool> {
    let pending = pending_restore_path();
    if !pending.exists() {
        return Ok(false);
    }

    if let Err(reason) = validate_backup_file(&pending).await {
        let invalid = pending.with_extension("restore.invalid");
        let _ = fs::rename(&pending, &invalid).await;
        tracing::error!(reason, path = %invalid.display(), "待恢复数据库校验失败，已保留原库");
        return Ok(false);
    }

    let db_path = db::database_path();
    let pre_restore = db_path.with_file_name(format!(
        "{}.pre-restore-{}",
        db_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("data.db"),
        Local::now().format("%Y%m%d-%H%M%S")
    ));

    // 连同 -wal / -shm 一起挪走，保证旧库仍可单独打开排查。
    for suffix in ["", "-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{suffix}", db_path.display()));
        if from.exists() {
            let to = PathBuf::from(format!("{}{suffix}", pre_restore.display()));
            fs::rename(&from, &to).await.with_context(|| {
                format!("备份旧数据库失败: {} -> {}", from.display(), to.display())
            })?;
        }
    }

    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", pending.display()));
        if sidecar.exists() {
            let _ = fs::remove_file(sidecar).await;
        }
    }

    if let Err(err) = fs::rename(&pending, &db_path).await {
        // 回滚旧库，避免既没有新库也没有旧库。
        for suffix in ["", "-wal", "-shm"] {
            let from = PathBuf::from(format!("{}{suffix}", pre_restore.display()));
            if from.exists() {
                let to = PathBuf::from(format!("{}{suffix}", db_path.display()));
                let _ = fs::rename(&from, &to).await;
            }
        }
        return Err(anyhow!("替换数据库文件失败: {err}"));
    }

    tracing::warn!(
        backup = %pending.display(),
        previous = %pre_restore.display(),
        "已应用待恢复数据库"
    );
    Ok(true)
}

/// 启动自动备份循环：启动 10 分钟后首次备份，之后每 24 小时一次。
pub fn start_auto_backup_task(db: DatabaseConnection) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(10 * 60)).await;
        loop {
            match create_auto_backup(&db).await {
                Ok(path) => tracing::info!(path = %path.display(), "自动备份完成"),
                Err(err) => tracing::warn!(?err, "自动备份失败"),
            }
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

/// 生成一份用于下载的临时快照，返回临时文件路径（调用方负责读取后删除）。
pub async fn create_temp_snapshot(conn: &DatabaseConnection) -> anyhow::Result<PathBuf> {
    let dir = std::env::temp_dir().join("mrecord-backup");
    fs::create_dir_all(&dir).await?;
    let path = dir.join(format!("{}.db", Uuid::new_v4().simple()));
    vacuum_into(conn, &path).await?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (DatabaseConnection, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "mrecord_backup_test_{}.db",
            Uuid::new_v4().simple()
        ));
        let conn = Database::connect(format!("sqlite://{}?mode=rwc", path.display()))
            .await
            .expect("connect");
        conn.execute_unprepared(include_str!("../../schema.sql"))
            .await
            .expect("schema");
        migration::run(&conn).await.expect("migrate");
        (conn, path)
    }

    async fn cleanup(path: &Path) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", path.display())).await;
        }
    }

    #[tokio::test]
    async fn creates_snapshot_and_validates_it() {
        let (conn, _path) = temp_db().await;
        let snapshot = create_temp_snapshot(&conn).await.expect("snapshot");
        let version = validate_backup_file(&snapshot).await.expect("validate");
        assert_eq!(version, migration::LATEST_VERSION);
        cleanup(&snapshot).await;
        conn.close().await.expect("close");
    }

    #[tokio::test]
    async fn rejects_non_sqlite_file() {
        let path =
            std::env::temp_dir().join(format!("mrecord_backup_bad_{}.db", Uuid::new_v4().simple()));
        fs::write(&path, b"not a sqlite database at all, but long enough")
            .await
            .expect("write");
        assert!(validate_backup_file(&path).await.is_err());
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn resolves_only_plain_backup_names() {
        assert!(resolve_backup_file("../data.db").is_err());
        assert!(resolve_backup_file("sub/data.db").is_err());
        assert!(resolve_backup_file("data.db").is_err());
    }
}
