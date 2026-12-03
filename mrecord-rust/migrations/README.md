# Schema 迁移目录（MR-00A）

- 文件名：`V{版本号}__{描述}.sql`，例如 `V2__add_account_archived.sql`。
- 版本号从 **2** 开始、连续递增；**1 是基线**，对应仓库根目录的 `schema.sql`，不要在这里建 `V1`。
- 一个文件可以包含多条语句，执行器会把整个文件放在同一个事务里，并在成功后把
  `SYS_SCHEMA_VERSION` 更新为该版本号。
- Rust 端：`build.rs` 在编译期扫描本目录，自动生成迁移注册表，新增文件后重新 `cargo build` 即可。
- Java 端：仅当该变更属于 Java 冻结线（v2.2.x）的安全/数据兼容修复时，才把同名文件复制到 `mrecord-java/src/main/resources/db/migration/`；普通新功能迁移只留在 Rust。
- 两端必须保持**文件名与版本号一致**，否则共用同一个 `data.db` 时会因为版本号对不上而拒绝启动。
- **已发布的迁移文件不可修改**：执行时会把 SQL 的 SHA-256 记入 `SYS_SCHEMA_MIGRATION`，两端启动都会校验；
  需要修正就新增下一个版本。
- `schema.sql` 已冻结为 v1 基线，新增功能不要改它，全部走版本文件。
