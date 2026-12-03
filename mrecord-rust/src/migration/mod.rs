//! 数据库 schema 版本管理（MR-00A）
//!
//! 与 Java 端 `com.dcz.mrecord.migration` 使用完全相同的表结构、版本号与迁移顺序：
//!
//! - `SYS_SCHEMA_VERSION` 单行记录当前 schema 版本；
//! - 基线版本 [`BASELINE_VERSION`] 对应 v2.2.1 的 `schema.sql`（含金额列 REAL 归一化）；
//! - 之后每个版本对应 `migrations/V{n}__*.sql`，在事务内执行并更新版本号；
//! - 数据库版本高于程序支持版本时拒绝启动，避免旧程序误操作新库。
//!
//! 新增迁移的步骤：
//! 1. 在 `migrations/` 下新建 `V{n}__描述.sql`（n 从 2 开始连续递增，1 是基线）；
//! 2. 重新 `cargo build`：`build.rs` 会自动扫描目录并生成 [`MIGRATIONS`] 与
//!    [`LATEST_VERSION`]，无需改 Rust 代码；
//! 3. 把同名 SQL 文件放到 Java 端 `src/main/resources/db/migration/`，Java 启动时自动扫描。

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement, TransactionTrait};
use sha2::{Digest, Sha256};

/// 基线版本：v2.2.1 及更早版本创建的数据库，在补齐金额列类型后统一视为该版本。
pub const BASELINE_VERSION: i64 = 1;

/// 一条版本迁移：目标版本号 + 该版本要执行的 SQL（可含多条语句）。
pub struct Migration {
    /// 迁移完成后的 schema 版本号。
    pub version: i64,
    /// 在事务内执行的 SQL 脚本。
    pub sql: &'static str,
}

// `MIGRATIONS` 与 `LATEST_VERSION` 由 `build.rs` 扫描 `migrations/V{n}__描述.sql` 后生成，
// SQL 全部保留在独立文件中，本模块只负责执行。
include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

/// 按程序内置的 [`MIGRATIONS`] 把数据库升级到 [`LATEST_VERSION`]。
pub async fn run(conn: &DatabaseConnection) -> Result<(), DbErr> {
    run_with(conn, MIGRATIONS, LATEST_VERSION).await
}

/// 迁移执行器（可注入迁移列表，便于单元测试）。
///
/// 调用前必须已执行 `schema.sql`（其中创建 `SYS_SCHEMA_VERSION`）。若表为空则视为基线
/// 数据库：写入 [`BASELINE_VERSION`] 后再执行更高版本的迁移。每条迁移与版本号更新在
/// 同一个事务内完成，失败则回滚并返回错误。
pub async fn run_with(
    conn: &DatabaseConnection,
    migrations: &[Migration],
    latest_version: i64,
) -> Result<(), DbErr> {
    let current = match read_version(conn).await? {
        Some(version) => version,
        None => {
            insert_version(conn, BASELINE_VERSION).await?;
            BASELINE_VERSION
        }
    };

    if current > latest_version {
        return Err(DbErr::Custom(format!(
            "数据库 schema 版本 {current} 高于程序支持的 {latest_version}，请升级程序后再启动"
        )));
    }

    verify_checksums(conn, migrations, current).await?;

    for target in (current + 1)..=latest_version {
        let migration = migrations
            .iter()
            .find(|migration| migration.version == target)
            .ok_or_else(|| DbErr::Custom(format!("缺少目标版本 {target} 的迁移脚本")))?;
        apply_migration(conn, migration).await?;
    }

    Ok(())
}

/// 校验一个待恢复备份的 schema 版本与迁移校验和。
///
/// 与启动流程的校验逻辑一致，但允许版本等于当前程序的最新版本；
/// 备份来自更高版本时拒绝，避免旧程序打开新库导致数据损坏。
pub async fn validate_backup(conn: &DatabaseConnection) -> Result<i64, DbErr> {
    let current = read_version(conn).await?.ok_or_else(|| {
        DbErr::Custom("备份缺少 SYS_SCHEMA_VERSION 表或版本记录，不是有效的 Mrecord 数据库".into())
    })?;

    if current < BASELINE_VERSION {
        return Err(DbErr::Custom(format!(
            "备份 schema 版本 {current} 低于基线版本 {BASELINE_VERSION}，无法恢复"
        )));
    }
    if current > LATEST_VERSION {
        return Err(DbErr::Custom(format!(
            "备份 schema 版本 {current} 高于当前程序支持的 {LATEST_VERSION}，请先升级程序"
        )));
    }

    verify_checksums(conn, MIGRATIONS, current).await?;
    Ok(current)
}

/// 迁移 SQL 的 SHA-256 十六进制校验和。
fn sql_checksum(sql: &str) -> String {
    let digest = Sha256::digest(sql.as_bytes());
    let mut checksum = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut checksum, "{byte:02x}").expect("写入校验和失败");
    }
    checksum
}

/// 校验已执行迁移的 SQL 是否被改动，并为旧库补记缺失的校验和。
async fn verify_checksums(
    conn: &DatabaseConnection,
    migrations: &[Migration],
    current: i64,
) -> Result<(), DbErr> {
    let rows = conn
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT VERSION, CHECKSUM FROM SYS_SCHEMA_MIGRATION ORDER BY VERSION",
        ))
        .await?;

    for row in rows {
        let version: i64 = row.try_get("", "VERSION")?;
        if version > current {
            return Err(DbErr::Custom(format!(
                "迁移记录 V{version} 高于当前 schema 版本 {current}，数据库可能被回滚过"
            )));
        }

        let recorded: String = row.try_get("", "CHECKSUM")?;
        let migration = migrations
            .iter()
            .find(|item| item.version == version)
            .ok_or_else(|| {
                DbErr::Custom(format!(
                    "已执行的迁移 V{version} 缺少对应 SQL 文件，请恢复该文件后再启动"
                ))
            })?;
        let actual = sql_checksum(migration.sql);
        if actual != recorded {
            return Err(DbErr::Custom(format!(
                "迁移 V{version} 的 SQL 与执行时不一致（记录 {recorded}，实际 {actual}）；\
                 已发布的迁移文件不可修改，请新增版本"
            )));
        }
    }

    // 兼容启用校验和之前升级过的数据库：已执行但没有记录的版本补记当前值。
    for migration in migrations.iter().filter(|item| item.version <= current) {
        let recorded = conn
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                format!(
                    "SELECT CHECKSUM FROM SYS_SCHEMA_MIGRATION WHERE VERSION = {}",
                    migration.version
                ),
            ))
            .await?;
        if recorded.is_none() {
            insert_checksum(conn, migration).await?;
        }
    }

    Ok(())
}

/// 记录一条已执行迁移的校验和；迁移与记录在同一事务内提交。
async fn insert_checksum<C>(conn: &C, migration: &Migration) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    let sql = format!(
        "INSERT OR REPLACE INTO SYS_SCHEMA_MIGRATION (VERSION, CHECKSUM) VALUES ({}, '{}')",
        migration.version,
        sql_checksum(migration.sql)
    );
    conn.execute_unprepared(&sql).await?;
    Ok(())
}

/// 读取当前 schema 版本；表为空时返回 `None`。
pub async fn read_version(conn: &DatabaseConnection) -> Result<Option<i64>, DbErr> {
    let row = conn
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT VERSION FROM SYS_SCHEMA_VERSION WHERE ID = 1",
        ))
        .await?;

    match row {
        Some(row) => Ok(Some(row.try_get("", "VERSION")?)),
        None => Ok(None),
    }
}

/// 写入基线版本（仅在版本表为空时调用）。
async fn insert_version(conn: &DatabaseConnection, version: i64) -> Result<(), DbErr> {
    let sql = format!("INSERT INTO SYS_SCHEMA_VERSION (ID, VERSION) VALUES (1, {version})");
    conn.execute_unprepared(&sql).await?;
    Ok(())
}

/// 在事务内执行一条迁移，并同步更新版本号。
async fn apply_migration(conn: &DatabaseConnection, migration: &Migration) -> Result<(), DbErr> {
    let tx = conn.begin().await?;

    tx.execute_unprepared(migration.sql).await?;

    let sql = format!(
        "UPDATE SYS_SCHEMA_VERSION SET VERSION = {}, UPDATED_AT = CURRENT_TIMESTAMP WHERE ID = 1",
        migration.version
    );
    tx.execute_unprepared(&sql).await?;

    insert_checksum(&tx, migration).await?;

    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::Database;

    fn temp_db_url() -> (String, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "mrecord_migration_test_{}.db",
            uuid::Uuid::new_v4()
        ));
        (format!("sqlite://{}?mode=rwc", path.display()), path)
    }

    async fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let file = format!("{}{}", path.display(), suffix);
            let _ = tokio::fs::remove_file(file).await;
        }
    }

    async fn connect_with_schema(url: &str) -> DatabaseConnection {
        let conn = Database::connect(url).await.expect("connect");
        conn.execute_unprepared(include_str!("../../schema.sql"))
            .await
            .expect("init schema");
        conn
    }

    async fn version(conn: &DatabaseConnection) -> Option<i64> {
        read_version(conn).await.expect("read version")
    }

    async fn table_exists(conn: &DatabaseConnection, name: &str) -> bool {
        let row = conn
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                format!("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '{name}'"),
            ))
            .await
            .expect("query sqlite_master");
        row.is_some()
    }

    #[tokio::test]
    async fn initializes_empty_database_to_latest() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;

        run(&conn).await.expect("migrate");

        assert_eq!(version(&conn).await, Some(LATEST_VERSION));
        // 幂等：重复执行不报错、版本不变。
        run(&conn).await.expect("migrate again");
        assert_eq!(version(&conn).await, Some(LATEST_VERSION));

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn applies_synthetic_migration_and_updates_version() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;

        run_with(&conn, &[], 1).await.expect("baseline");

        let migrations = [Migration {
            version: 2,
            sql: "CREATE TABLE MIGRATION_TEST (ID INTEGER PRIMARY KEY);",
        }];
        run_with(&conn, &migrations, 2).await.expect("apply v2");

        assert_eq!(version(&conn).await, Some(2));
        assert!(table_exists(&conn, "MIGRATION_TEST").await);

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn rolls_back_failed_migration() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;

        run_with(&conn, &[], 1).await.expect("baseline");

        let migrations = [Migration {
            version: 2,
            sql: "CREATE TABLE MIGRATION_BAD (ID INTEGER); THIS IS NOT SQL;",
        }];
        let result = run_with(&conn, &migrations, 2).await;

        assert!(result.is_err(), "非法迁移应当失败");
        assert_eq!(version(&conn).await, Some(1), "失败后版本号不得前移");
        assert!(
            !table_exists(&conn, "MIGRATION_BAD").await,
            "失败迁移中已执行的语句必须回滚"
        );

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn rejects_database_newer_than_program() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;

        run_with(&conn, &[], 1).await.expect("baseline");
        conn.execute_unprepared("UPDATE SYS_SCHEMA_VERSION SET VERSION = 99 WHERE ID = 1")
            .await
            .expect("bump version");

        let result = run_with(&conn, &[], 1).await;
        assert!(result.is_err(), "数据库版本更高时应拒绝启动");

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn errors_when_migration_script_missing() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;

        run_with(&conn, &[], 1).await.expect("baseline");

        let result = run_with(&conn, &[], 2).await;
        assert!(result.is_err(), "缺少 v2 脚本时应报错");

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[test]
    fn checksum_matches_sha256_reference() {
        assert_eq!(
            sql_checksum("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[tokio::test]
    async fn rejects_modified_migration() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;
        let migrations = [Migration {
            version: 2,
            sql: "CREATE TABLE MIGRATION_A (ID INTEGER);",
        }];
        run_with(&conn, &migrations, 2).await.expect("apply v2");

        conn.execute_unprepared(
            "UPDATE SYS_SCHEMA_MIGRATION SET CHECKSUM = 'deadbeef' WHERE VERSION = 2",
        )
        .await
        .expect("tamper checksum");

        let result = run_with(&conn, &migrations, 2).await;
        assert!(result.is_err(), "迁移 SQL 被改动后应拒绝启动");

        conn.close().await.expect("close");
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn rejects_missing_applied_migration_script() {
        let (url, path) = temp_db_url();
        let conn = connect_with_schema(&url).await;
        let migrations = [Migration {
            version: 2,
            sql: "CREATE TABLE MIGRATION_A (ID INTEGER);",
        }];
        run_with(&conn, &migrations, 2).await.expect("apply v2");

        let next = [Migration {
            version: 3,
            sql: "CREATE TABLE MIGRATION_C (ID INTEGER);",
        }];
        let result = run_with(&conn, &next, 3).await;
        assert!(result.is_err(), "缺少已执行迁移 V2 的脚本时应报错");

        conn.close().await.expect("close");
        cleanup(&path).await;
    }
}
