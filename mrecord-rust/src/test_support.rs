//! 测试专用工具。
//!
//! 各业务模块的测试统一通过 [`setup_test_db`] 建立内存库：直接复用生产的
//! `schema.sql` + 版本化迁移初始化流程，避免每个测试再手写一份建表 DDL。
//! 这样新增表/列时只需改 `schema.sql` 或新增迁移，测试库自动跟上。

use sea_orm::DatabaseConnection;

/// 建立带完整 schema（含所有迁移）的独立内存 SQLite 连接。
pub(crate) async fn setup_test_db() -> DatabaseConnection {
    crate::db::connect_with_url("sqlite::memory:").await
}

/// 与 [`setup_test_db`] 相同，但使用**每个测试独立命名**的 shared-cache 内存库。
///
/// 导出、清理、年度总结等测试会并发开多个连接/任务，需要共享同一个内存库；
/// 命名后不同测试之间不会互相串数据（匿名 `:memory:` 在连接池下尤其不可靠）。
pub(crate) async fn setup_shared_test_db() -> DatabaseConnection {
    let name = format!("mrecord_test_{}", uuid::Uuid::new_v4().simple());
    let url = format!("sqlite:file:{name}?mode=memory&cache=shared");
    crate::db::connect_with_url(&url).await
}
