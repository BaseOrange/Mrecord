package com.dcz.mrecord.migration;

import java.sql.Connection;
import java.util.List;
import java.util.Map;
import javax.sql.DataSource;
import org.springframework.core.io.ClassPathResource;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.datasource.DataSourceUtils;
import org.springframework.jdbc.datasource.init.ScriptUtils;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.support.TransactionTemplate;

/**
 * 把 v2.2.1 老库的 TEXT 金额列原地归一化为 REAL（MR-00A）。
 *
 * <p>对应 Rust 端 {@code src/db.rs} 的 {@code patch_money_column_types} 与
 * {@code MONEY_SCHEMA_PATCH_SQL}。Java 版 schema.sql 曾把金额列建成 TEXT，而 Rust 端
 * SeaORM 按 REAL 解码；统一到 REAL 后两端可以共用同一个数据库文件。</p>
 *
 * <p>仅在 {@code SYS_SCHEMA_VERSION} 为空（尚未建立基线版本）时调用，执行前先通过
 * {@code PRAGMA table_info} 判断是否确实需要转换，已是 REAL 时直接跳过。</p>
 */
public class LegacyMoneyNormalizer {

    private static final String SCRIPT_LOCATION = "db/migration/normalize_money_columns.sql";

    private final DataSource dataSource;
    private final JdbcTemplate jdbc;
    private final TransactionTemplate transaction;

    public LegacyMoneyNormalizer(DataSource dataSource, PlatformTransactionManager transactionManager) {
        this.dataSource = dataSource;
        this.jdbc = new JdbcTemplate(dataSource);
        this.transaction = new TransactionTemplate(transactionManager);
    }

    /**
     * 需要时执行归一化；已是 REAL 或表不存在时不做任何事。
     */
    public void normalizeIfNeeded() {
        if (!isRequired()) {
            return;
        }
        transaction.executeWithoutResult(status -> {
            Connection connection = DataSourceUtils.getConnection(dataSource);
            try {
                ScriptUtils.executeSqlScript(connection, new ClassPathResource(SCRIPT_LOCATION));
            } finally {
                DataSourceUtils.releaseConnection(connection, dataSource);
            }
        });
    }

    /**
     * 检查 {@code FIN_MONTH_ITEM_RECORD.MR_ITEM_VALUE} 是否仍为旧版 TEXT 类型。
     */
    private boolean isRequired() {
        List<Map<String, Object>> columns = jdbc.queryForList(
                "PRAGMA table_info(FIN_MONTH_ITEM_RECORD)");
        return columns.stream().anyMatch(row ->
                "MR_ITEM_VALUE".equalsIgnoreCase(String.valueOf(row.get("name")))
                        && "TEXT".equalsIgnoreCase(String.valueOf(row.get("type"))));
    }
}
