package com.dcz.mrecord.migration;

import javax.sql.DataSource;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.core.Ordered;
import org.springframework.core.annotation.Order;
import org.springframework.stereotype.Component;
import org.springframework.transaction.PlatformTransactionManager;

/**
 * 启动时执行 schema 迁移（MR-00A）。
 *
 * <p>对应 Rust 端 {@code db::connect} 中 {@code schema.sql} → 金额列归一化 →
 * {@code migration::run} 的启动顺序。Spring 的 {@code schema.sql} 由
 * {@code DataSourceScriptDatabaseInitializer} 在容器刷新阶段执行，本类作为
 * {@link ApplicationRunner} 在其之后运行，因此这里可以直接补齐版本号并执行后续迁移。</p>
 *
 * <p>迁移失败会抛出异常，Spring Boot 随即终止启动，避免带着半迁移的 schema 提供服务。</p>
 */
@Component
@Order(Ordered.HIGHEST_PRECEDENCE)
public class SchemaMigrationInitializer implements ApplicationRunner {

    private final MigrationRunner runner;
    private final LegacyMoneyNormalizer normalizer;

    public SchemaMigrationInitializer(DataSource dataSource,
                                      PlatformTransactionManager transactionManager) {
        this.runner = new MigrationRunner(dataSource, transactionManager);
        this.normalizer = new LegacyMoneyNormalizer(dataSource, transactionManager);
    }

    @Override
    public void run(ApplicationArguments args) {
        // 与 Rust 端顺序一致：先补齐老库金额列类型（幂等），再写入/升级版本号。
        normalizer.normalizeIfNeeded();
        runner.run(Migrations.ALL, Migrations.LATEST_VERSION);
    }
}
