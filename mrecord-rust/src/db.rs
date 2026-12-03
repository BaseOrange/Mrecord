//! 数据库连接与初始化
//!
//! 对应 Java: Spring Boot 启动时执行 `src/main/resources/schema.sql` 初始化 SQLite 数据库。

use std::path::PathBuf;

use sea_orm::{
    ConnectionTrait, Database, DatabaseConnection, DbBackend, FromQueryResult, Statement,
};

/// 默认数据库文件名（相对进程工作目录）。
///
/// 飞牛应用的工作目录即应用数据目录，因此默认落在 `data/data.db`。
pub const DEFAULT_DATABASE_FILE: &str = "data.db";

const SCHEMA_SQL: &str = include_str!("../schema.sql");
const MONEY_SCHEMA_PATCH_SQL: &str = r#"
BEGIN;

ALTER TABLE FIN_MONTH_RECORD RENAME TO FIN_MONTH_RECORD_OLD;
CREATE TABLE FIN_MONTH_RECORD (
    MR_ID              TEXT PRIMARY KEY,
    MR_USER_ID         TEXT,
    MR_BOOK_ID         TEXT,
    MR_YEAR            INTEGER,
    MR_MONTH           INTEGER,
    MR_TOTAL_ASSET     REAL,
    MR_TOTAL_LIABILITY REAL,
    MR_NET_ASSET       REAL,
    MR_MONTH_ON_MONTH  REAL,
    MR_YEAR_ON_YEAR    REAL,
    MR_NOTE            TEXT,
    MR_CREATE_BY       TEXT,
    MR_CREATE_TIME     TEXT DEFAULT CURRENT_TIMESTAMP,
    MR_UPDATE_BY       TEXT,
    MR_UPDATE_TIME     TEXT,
    MR_IS_DELETED      INTEGER DEFAULT 0
);
INSERT INTO FIN_MONTH_RECORD SELECT
    MR_ID,
    MR_USER_ID,
    MR_BOOK_ID,
    MR_YEAR,
    MR_MONTH,
    CAST(MR_TOTAL_ASSET AS REAL),
    CAST(MR_TOTAL_LIABILITY AS REAL),
    CAST(MR_NET_ASSET AS REAL),
    CAST(MR_MONTH_ON_MONTH AS REAL),
    CAST(MR_YEAR_ON_YEAR AS REAL),
    MR_NOTE,
    MR_CREATE_BY,
    MR_CREATE_TIME,
    MR_UPDATE_BY,
    MR_UPDATE_TIME,
    MR_IS_DELETED
FROM FIN_MONTH_RECORD_OLD;
DROP TABLE FIN_MONTH_RECORD_OLD;

ALTER TABLE FIN_MONTH_ITEM_RECORD RENAME TO FIN_MONTH_ITEM_RECORD_OLD;
CREATE TABLE FIN_MONTH_ITEM_RECORD (
    MR_ID               TEXT PRIMARY KEY,
    MR_YEAR             INTEGER,
    MR_MONTH            INTEGER,
    MR_BOOK_ID          TEXT,
    MR_TEMPLATE_ITEM_ID TEXT,
    MR_ITEM_VALUE       REAL,
    MR_CREATE_BY        TEXT,
    MR_CREATE_TIME      TEXT DEFAULT CURRENT_TIMESTAMP,
    MR_UPDATE_BY        TEXT,
    MR_UPDATE_TIME      TEXT,
    MR_IS_DELETED       INTEGER DEFAULT 0
);
INSERT INTO FIN_MONTH_ITEM_RECORD SELECT
    MR_ID,
    MR_YEAR,
    MR_MONTH,
    MR_BOOK_ID,
    MR_TEMPLATE_ITEM_ID,
    CAST(MR_ITEM_VALUE AS REAL),
    MR_CREATE_BY,
    MR_CREATE_TIME,
    MR_UPDATE_BY,
    MR_UPDATE_TIME,
    MR_IS_DELETED
FROM FIN_MONTH_ITEM_RECORD_OLD;
DROP TABLE FIN_MONTH_ITEM_RECORD_OLD;

ALTER TABLE SYS_BACKUP_MONTH_RECORD RENAME TO SYS_BACKUP_MONTH_RECORD_OLD;
CREATE TABLE SYS_BACKUP_MONTH_RECORD (
    MR_ID              TEXT PRIMARY KEY,
    MR_USER_ID         TEXT,
    MR_BOOK_ID         TEXT,
    MR_YEAR            INTEGER,
    MR_MONTH           INTEGER,
    MR_TOTAL_ASSET     REAL,
    MR_TOTAL_LIABILITY REAL,
    MR_NET_ASSET       REAL,
    MR_MONTH_ON_MONTH  REAL,
    MR_YEAR_ON_YEAR    REAL,
    MR_NOTE            TEXT,
    MR_CREATE_BY       TEXT,
    MR_CREATE_TIME     TEXT DEFAULT CURRENT_TIMESTAMP,
    MR_UPDATE_BY       TEXT,
    MR_UPDATE_TIME     TEXT,
    MR_IS_DELETED      INTEGER DEFAULT 0
);
INSERT INTO SYS_BACKUP_MONTH_RECORD SELECT
    MR_ID,
    MR_USER_ID,
    MR_BOOK_ID,
    MR_YEAR,
    MR_MONTH,
    CAST(MR_TOTAL_ASSET AS REAL),
    CAST(MR_TOTAL_LIABILITY AS REAL),
    CAST(MR_NET_ASSET AS REAL),
    CAST(MR_MONTH_ON_MONTH AS REAL),
    CAST(MR_YEAR_ON_YEAR AS REAL),
    MR_NOTE,
    MR_CREATE_BY,
    MR_CREATE_TIME,
    MR_UPDATE_BY,
    MR_UPDATE_TIME,
    MR_IS_DELETED
FROM SYS_BACKUP_MONTH_RECORD_OLD;
DROP TABLE SYS_BACKUP_MONTH_RECORD_OLD;

ALTER TABLE SYS_BACKUP_MONTH_ITEM_RECORD RENAME TO SYS_BACKUP_MONTH_ITEM_RECORD_OLD;
CREATE TABLE SYS_BACKUP_MONTH_ITEM_RECORD (
    MR_ID               TEXT PRIMARY KEY,
    MR_YEAR             INTEGER,
    MR_MONTH            INTEGER,
    MR_BOOK_ID          TEXT,
    MR_TEMPLATE_ITEM_ID TEXT,
    MR_ITEM_VALUE       REAL,
    MR_CREATE_BY        TEXT,
    MR_CREATE_TIME      TEXT DEFAULT CURRENT_TIMESTAMP,
    MR_UPDATE_BY        TEXT,
    MR_UPDATE_TIME      TEXT,
    MR_IS_DELETED       INTEGER DEFAULT 0
);
INSERT INTO SYS_BACKUP_MONTH_ITEM_RECORD SELECT
    MR_ID,
    MR_YEAR,
    MR_MONTH,
    MR_BOOK_ID,
    MR_TEMPLATE_ITEM_ID,
    CAST(MR_ITEM_VALUE AS REAL),
    MR_CREATE_BY,
    MR_CREATE_TIME,
    MR_UPDATE_BY,
    MR_UPDATE_TIME,
    MR_IS_DELETED
FROM SYS_BACKUP_MONTH_ITEM_RECORD_OLD;
DROP TABLE SYS_BACKUP_MONTH_ITEM_RECORD_OLD;

COMMIT;
"#;

/// 当前数据库文件路径。
///
/// 默认 `data.db`，可用 `MRECORD_DB_PATH` 覆盖；备份 / 恢复功能依赖同一份路径，
/// 避免两边各写死一次。
pub fn database_path() -> PathBuf {
    std::env::var_os("MRECORD_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DATABASE_FILE))
}

/// 当前数据库连接串。
pub fn database_url() -> String {
    format!("sqlite://{}?mode=rwc", database_path().display())
}

/// 建立 SQLite 连接并执行与 Java 项目一致的 schema.sql 初始化脚本。
pub async fn connect() -> DatabaseConnection {
    connect_with_url(&database_url()).await
}

/// 与 [`connect`] 相同，但允许指定数据库 URL（供单元测试使用临时库）。
///
/// 启动顺序（与 Java 端 `SchemaMigrationInitializer` 保持一致）：
/// 1. 执行 `schema.sql`（全部 `CREATE TABLE IF NOT EXISTS`，对老库只补缺失表）；
/// 2. 归一化历史金额列（TEXT → REAL）；
/// 3. 执行 schema 版本迁移（见 [`crate::migration`]）。
pub(crate) async fn connect_with_url(db_url: &str) -> DatabaseConnection {
    let conn = Database::connect(db_url)
        .await
        .expect("Failed to connect to database");

    conn.execute_unprepared(SCHEMA_SQL)
        .await
        .expect("Failed to initialize database schema");

    patch_money_column_types(&conn).await;

    crate::migration::run(&conn)
        .await
        .expect("Failed to initialize database schema version");

    conn
}

/// 修复早期 schema.sql 将金额字段建成 TEXT，导致 SeaORM Decimal 按 REAL 解码失败的问题。
async fn patch_money_column_types(conn: &DatabaseConnection) {
    if !is_money_schema_patch_required(conn).await {
        return;
    }

    conn.execute_unprepared(MONEY_SCHEMA_PATCH_SQL)
        .await
        .expect("Failed to patch money column types");
}

/// PRAGMA table_info 查询结果行（Sea-ORM 2.0 的 `query_all` 只接受 `StatementBuilder`，
/// 原生 SQL 查询需经 `FromQueryResult` 结构体承载）。
///
/// 注意：`FromQueryResult` 派生宏不识别实体模型用的 `column_name` 属性（那是
/// `DeriveEntityModel` 的），只识别 `alias`/`from_alias`。PRAGMA 返回的列名是
/// 小写的 `type`，与 Rust 关键字冲突无法直接作字段名，故此处用 `alias = "type"`。
#[derive(Clone, Debug, PartialEq, FromQueryResult)]
struct PragmaColumnRow {
    name: String,
    #[sea_orm(alias = "type")]
    column_type: String,
}

/// 检查 FIN_MONTH_ITEM_RECORD.MR_ITEM_VALUE 是否仍为旧版 TEXT 类型。
async fn is_money_schema_patch_required(conn: &DatabaseConnection) -> bool {
    let rows = PragmaColumnRow::find_by_statement(Statement::from_string(
        DbBackend::Sqlite,
        "PRAGMA table_info(FIN_MONTH_ITEM_RECORD)",
    ))
    .all(conn)
    .await
    .expect("Failed to inspect FIN_MONTH_ITEM_RECORD schema");

    rows.into_iter().any(|row| {
        row.name.eq_ignore_ascii_case("MR_ITEM_VALUE")
            && row.column_type.eq_ignore_ascii_case("TEXT")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db_url() -> (String, std::path::PathBuf) {
        let path =
            std::env::temp_dir().join(format!("mrecord_db_test_{}.db", uuid::Uuid::new_v4()));
        (format!("sqlite://{}?mode=rwc", path.display()), path)
    }

    async fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let file = format!("{}{}", path.display(), suffix);
            let _ = tokio::fs::remove_file(file).await;
        }
    }

    async fn schema_version(conn: &DatabaseConnection) -> i64 {
        let row = conn
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT VERSION FROM SYS_SCHEMA_VERSION WHERE ID = 1",
            ))
            .await
            .expect("query schema version")
            .expect("schema version row");
        row.try_get("", "VERSION").expect("decode version")
    }

    /// 全新数据库：schema.sql 建表后执行全部迁移到最新版本，金额列为 REAL。
    #[tokio::test]
    async fn initializes_fresh_database_at_baseline() {
        let (url, path) = temp_db_url();

        let conn = connect_with_url(&url).await;
        assert_eq!(
            schema_version(&conn).await,
            crate::migration::LATEST_VERSION
        );
        assert!(!is_money_schema_patch_required(&conn).await);
        conn.close().await.expect("close");

        // 重复启动保持幂等。
        let conn = connect_with_url(&url).await;
        assert_eq!(
            schema_version(&conn).await,
            crate::migration::LATEST_VERSION
        );
        conn.close().await.expect("close");

        cleanup(&path).await;
    }

    /// v2.2.1 老库（金额列 TEXT）：启动时先归一化为 REAL，再执行迁移到最新版本，数据不丢。
    #[tokio::test]
    async fn upgrades_legacy_text_money_database() {
        let (url, path) = temp_db_url();

        let legacy = Database::connect(&url).await.expect("connect legacy");
        let legacy_schema = include_str!("../schema.sql").replace("REAL", "TEXT");
        legacy
            .execute_unprepared(&legacy_schema)
            .await
            .expect("create legacy schema");
        legacy
            .execute_unprepared(
                "INSERT INTO FIN_MONTH_ITEM_RECORD \
                 (MR_ID, MR_YEAR, MR_MONTH, MR_BOOK_ID, MR_TEMPLATE_ITEM_ID, MR_ITEM_VALUE, \
                  MR_CREATE_BY, MR_CREATE_TIME, MR_IS_DELETED) \
                 VALUES ('item-1', 2026, 11, 'book-1', 'tpl-1', '123.45', \
                         'tester', '2026-11-30 10:00:00', 0)",
            )
            .await
            .expect("insert legacy row");
        assert!(is_money_schema_patch_required(&legacy).await);
        legacy.close().await.expect("close legacy");

        let conn = connect_with_url(&url).await;
        assert_eq!(
            schema_version(&conn).await,
            crate::migration::LATEST_VERSION
        );
        assert!(
            !is_money_schema_patch_required(&conn).await,
            "启动后金额列应为 REAL"
        );

        let row = conn
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT MR_ITEM_VALUE FROM FIN_MONTH_ITEM_RECORD WHERE MR_ID = 'item-1'",
            ))
            .await
            .expect("query legacy row")
            .expect("legacy row exists");
        let value: f64 = row.try_get("", "MR_ITEM_VALUE").expect("decode money");
        assert!((value - 123.45).abs() < f64::EPSILON, "金额应原样保留");

        conn.close().await.expect("close");
        cleanup(&path).await;
    }
}
