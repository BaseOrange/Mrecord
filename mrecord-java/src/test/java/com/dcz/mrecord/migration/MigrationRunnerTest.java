package com.dcz.mrecord.migration;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.sql.Connection;
import java.util.List;
import javax.sql.DataSource;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.core.io.ByteArrayResource;
import org.springframework.core.io.ClassPathResource;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.datasource.DataSourceTransactionManager;
import org.springframework.jdbc.datasource.init.ScriptUtils;
import org.sqlite.SQLiteDataSource;

/**
 * MR-00A：schema 版本迁移与老库金额列归一化测试。
 *
 * <p>与 Rust 端 {@code src/migration/mod.rs}、{@code src/db.rs} 的测试覆盖同一组场景：
 * 全新库标记基线、重复启动幂等、合成迁移可执行且失败回滚、拒绝更高版本、TEXT 金额列升级。</p>
 */
class MigrationRunnerTest {

    @TempDir
    Path tempDir;

    private DataSource dataSource;
    private JdbcTemplate jdbc;
    private MigrationRunner runner;
    private LegacyMoneyNormalizer normalizer;

    @BeforeEach
    void setUp() {
        SQLiteDataSource sqlite = new SQLiteDataSource();
        sqlite.setUrl("jdbc:sqlite:" + tempDir.resolve("mrecord.db"));
        dataSource = sqlite;
        jdbc = new JdbcTemplate(sqlite);
        DataSourceTransactionManager transactionManager = new DataSourceTransactionManager(sqlite);
        runner = new MigrationRunner(sqlite, transactionManager);
        normalizer = new LegacyMoneyNormalizer(sqlite, transactionManager);
    }

    @Test
    void freshDatabaseIsStampedWithBaseline() throws Exception {
        executeScript(new ClassPathResource("schema.sql"));

        // 用空迁移清单验证执行器本身，不依赖仓库当前是否已有迁移文件。
        runner.run(List.of(), Migrations.BASELINE_VERSION);
        assertEquals(Migrations.BASELINE_VERSION, runner.readVersion());

        // 重复启动保持幂等。
        runner.run(List.of(), Migrations.BASELINE_VERSION);
        assertEquals(Migrations.BASELINE_VERSION, runner.readVersion());
    }

    @Test
    void appliesSyntheticMigrationAndRollsBackOnFailure() throws Exception {
        executeScript(new ClassPathResource("schema.sql"));
        runner.run(List.of(), 1);

        runner.run(List.of(new Migration(2, sql("CREATE TABLE MIGRATION_TEST (ID INTEGER PRIMARY KEY);"))), 2);
        assertEquals(2, runner.readVersion());
        assertTrue(tableExists("MIGRATION_TEST"));

        assertThrows(RuntimeException.class, () -> runner.run(List.of(new Migration(3, sql(
                "CREATE TABLE MIGRATION_BAD (ID INTEGER);\nTHIS IS NOT SQL;"))), 3));
        assertEquals(2, runner.readVersion(), "失败后版本号不得前移");
        assertFalse(tableExists("MIGRATION_BAD"), "失败迁移中已执行的语句必须回滚");
    }

    @Test
    void rejectsDatabaseNewerThanProgram() throws Exception {
        executeScript(new ClassPathResource("schema.sql"));
        runner.run(List.of(), 1);
        jdbc.update("UPDATE SYS_SCHEMA_VERSION SET VERSION = 99 WHERE ID = 1");

        assertThrows(IllegalStateException.class, () -> runner.run(List.of(), 1));
    }

    @Test
    void normalizesLegacyTextMoneyColumnsAndKeepsData() throws Exception {
        executeScript(new ByteArrayResource(legacySchema().getBytes(StandardCharsets.UTF_8)));
        jdbc.update("""
                INSERT INTO FIN_MONTH_ITEM_RECORD
                    (MR_ID, MR_YEAR, MR_MONTH, MR_BOOK_ID, MR_TEMPLATE_ITEM_ID, MR_ITEM_VALUE,
                     MR_CREATE_BY, MR_CREATE_TIME, MR_IS_DELETED)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """, "item-1", 2026, 11, "book-1", "tpl-1", "123.45", "tester", "2026-11-30 10:00:00", 0);
        assertTrue(moneyColumnIsText(), "旧库金额列应为 TEXT");
        assertNull(runner.readVersion());

        normalizer.normalizeIfNeeded();
        runner.run(List.of(), 1);

        assertFalse(moneyColumnIsText(), "归一化后金额列应为 REAL");
        assertEquals(Migrations.BASELINE_VERSION, runner.readVersion());
        Double value = jdbc.queryForObject(
                "SELECT MR_ITEM_VALUE FROM FIN_MONTH_ITEM_RECORD WHERE MR_ID = 'item-1'", Double.class);
        assertEquals(123.45, value.doubleValue(), 1e-9, "金额应原样保留");
    }

    private void executeScript(org.springframework.core.io.Resource resource) throws Exception {
        try (Connection connection = dataSource.getConnection()) {
            ScriptUtils.executeSqlScript(connection, resource);
        }
    }

    private String legacySchema() throws Exception {
        try (var input = new ClassPathResource("schema.sql").getInputStream()) {
            return new String(input.readAllBytes(), StandardCharsets.UTF_8).replace("REAL", "TEXT");
        }
    }

    @Test
    void checksumMatchesRustSha256() {
        assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                MigrationRunner.sha256Hex("abc".getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    void rejectsModifiedMigration() throws Exception {
        executeScript(new ClassPathResource("schema.sql"));
        Migration v2 = new Migration(2, sql("CREATE TABLE MIGRATION_A (ID INTEGER);"));
        runner.run(List.of(v2), 2);

        jdbc.update("UPDATE SYS_SCHEMA_MIGRATION SET CHECKSUM = 'deadbeef' WHERE VERSION = 2");

        assertThrows(IllegalStateException.class, () -> runner.run(List.of(v2), 2));
    }

    @Test
    void rejectsMissingAppliedMigrationScript() throws Exception {
        executeScript(new ClassPathResource("schema.sql"));
        runner.run(List.of(new Migration(2, sql("CREATE TABLE MIGRATION_A (ID INTEGER);"))), 2);

        Migration v3 = new Migration(3, sql("CREATE TABLE MIGRATION_C (ID INTEGER);"));
        assertThrows(IllegalStateException.class, () -> runner.run(List.of(v3), 3));
    }

    private boolean moneyColumnIsText() {
        return jdbc.queryForList("PRAGMA table_info(FIN_MONTH_ITEM_RECORD)").stream()
                .anyMatch(row -> "MR_ITEM_VALUE".equalsIgnoreCase(String.valueOf(row.get("name")))
                        && "TEXT".equalsIgnoreCase(String.valueOf(row.get("type"))));
    }

    private boolean tableExists(String table) {
        Integer count = jdbc.queryForObject(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
                Integer.class, table);
        return count != null && count > 0;
    }

    private ByteArrayResource sql(String script) {
        return new ByteArrayResource(script.getBytes(StandardCharsets.UTF_8));
    }
}
