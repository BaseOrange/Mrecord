package com.dcz.mrecord.migration;

import java.io.IOException;
import java.io.InputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.sql.Connection;
import java.util.HexFormat;
import java.util.List;
import javax.sql.DataSource;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.dao.DataAccessException;
import org.springframework.jdbc.datasource.DataSourceUtils;
import org.springframework.jdbc.datasource.init.ScriptUtils;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.support.TransactionTemplate;

/**
 * 数据库 schema 版本迁移执行器（MR-00A）。
 *
 * <p>对应 Rust 端 {@code src/migration/mod.rs} 的 {@code run_with}：</p>
 * <ul>
 *     <li>假定 {@code schema.sql} 已创建 {@code SYS_SCHEMA_VERSION} 表；</li>
 *     <li>表为空时视为基线数据库，写入 {@link Migrations#BASELINE_VERSION}；</li>
 *     <li>数据库版本高于程序支持版本时抛异常拒绝启动；</li>
 *     <li>逐条执行更高版本迁移，迁移 SQL 与版本号更新在同一个事务内完成。</li>
 * </ul>
 */
public class MigrationRunner {

    /** 已执行迁移的版本与校验和。 */
    private record AppliedMigration(int version, String checksum) {
    }

    private final DataSource dataSource;
    private final JdbcTemplate jdbc;
    private final TransactionTemplate transaction;

    public MigrationRunner(DataSource dataSource, PlatformTransactionManager transactionManager) {
        this.dataSource = dataSource;
        this.jdbc = new JdbcTemplate(dataSource);
        this.transaction = new TransactionTemplate(transactionManager);
    }

    /**
     * 读取当前 schema 版本；版本表为空（老库或全新库）时返回 {@code null}。
     */
    public Integer readVersion() {
        try {
            List<Integer> versions = jdbc.queryForList(
                    "SELECT VERSION FROM SYS_SCHEMA_VERSION WHERE ID = 1", Integer.class);
            return versions.isEmpty() ? null : versions.get(0);
        } catch (DataAccessException e) {
            // 版本表尚未创建（老库或全新库），视为尚未建立基线。
            return null;
        }
    }

    /**
     * 按给定迁移清单把数据库升级到 {@code latestVersion}。
     *
     * @param migrations    迁移清单，必须覆盖 {@code current + 1 .. latestVersion} 的每个版本
     * @param latestVersion 程序支持的最新版本
     */
    public void run(List<Migration> migrations, int latestVersion) {
        Integer current = readVersion();
        if (current == null) {
            current = Migrations.BASELINE_VERSION;
            jdbc.update("INSERT INTO SYS_SCHEMA_VERSION (ID, VERSION) VALUES (1, ?)", current);
        }

        if (current > latestVersion) {
            throw new IllegalStateException("数据库 schema 版本 " + current
                    + " 高于程序支持的 " + latestVersion + "，请升级程序后再启动");
        }

        verifyChecksums(migrations, current);

        for (int target = current + 1; target <= latestVersion; target++) {
            int version = target;
            Migration migration = migrations.stream()
                    .filter(item -> item.version() == version)
                    .findFirst()
                    .orElseThrow(() -> new IllegalStateException(
                            "缺少目标版本 " + version + " 的迁移脚本"));
            apply(migration);
        }
    }

    /**
     * 在事务内执行一条迁移并更新版本号；任一语句失败则整体回滚。
     */
    private void apply(Migration migration) {
        transaction.executeWithoutResult(status -> {
            Connection connection = DataSourceUtils.getConnection(dataSource);
            try {
                ScriptUtils.executeSqlScript(connection, migration.resource());
            } finally {
                DataSourceUtils.releaseConnection(connection, dataSource);
            }
            jdbc.update(
                    "UPDATE SYS_SCHEMA_VERSION SET VERSION = ?, UPDATED_AT = CURRENT_TIMESTAMP WHERE ID = 1",
                    migration.version());
            insertChecksum(migration);
        });
    }

    /**
     * 校验已执行迁移的 SQL 是否被改动，并为旧库补记缺失的校验和。
     */
    private void verifyChecksums(List<Migration> migrations, int current) {
        List<AppliedMigration> applied = jdbc.query(
                "SELECT VERSION, CHECKSUM FROM SYS_SCHEMA_MIGRATION ORDER BY VERSION",
                (rs, rowNum) -> new AppliedMigration(rs.getInt(1), rs.getString(2)));

        for (AppliedMigration item : applied) {
            if (item.version() > current) {
                throw new IllegalStateException("迁移记录 V" + item.version()
                        + " 高于当前 schema 版本 " + current + "，数据库可能被回滚过");
            }
            Migration migration = migrations.stream()
                    .filter(candidate -> candidate.version() == item.version())
                    .findFirst()
                    .orElseThrow(() -> new IllegalStateException("已执行的迁移 V" + item.version()
                            + " 缺少对应 SQL 文件，请恢复该文件后再启动"));
            String actual = checksum(migration);
            if (!actual.equals(item.checksum())) {
                throw new IllegalStateException("迁移 V" + item.version()
                        + " 的 SQL 与执行时不一致（记录 " + item.checksum() + "，实际 " + actual
                        + "）；已发布的迁移文件不可修改，请新增版本");
            }
        }

        // 兼容启用校验和之前升级过的数据库：已执行但没有记录的版本补记当前值。
        for (Migration migration : migrations) {
            if (migration.version() <= current && !checksumExists(migration.version())) {
                insertChecksum(migration);
            }
        }
    }

    private boolean checksumExists(int version) {
        Integer count = jdbc.queryForObject(
                "SELECT COUNT(*) FROM SYS_SCHEMA_MIGRATION WHERE VERSION = ?", Integer.class, version);
        return count != null && count > 0;
    }

    private void insertChecksum(Migration migration) {
        jdbc.update(
                "INSERT OR REPLACE INTO SYS_SCHEMA_MIGRATION (VERSION, CHECKSUM) VALUES (?, ?)",
                migration.version(), checksum(migration));
    }

    private static String checksum(Migration migration) {
        try (InputStream input = migration.resource().getInputStream()) {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] buffer = new byte[8192];
            int read;
            while ((read = input.read(buffer)) != -1) {
                digest.update(buffer, 0, read);
            }
            return HexFormat.of().formatHex(digest.digest());
        } catch (IOException | NoSuchAlgorithmException e) {
            throw new IllegalStateException("读取迁移脚本失败：" + migration.resource(), e);
        }
    }

    /** 供测试校验与 Rust 端一致的 SHA-256 十六进制输出。 */
    static String sha256Hex(byte[] bytes) {
        try {
            return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException("当前 JRE 不支持 SHA-256", e);
        }
    }
}
