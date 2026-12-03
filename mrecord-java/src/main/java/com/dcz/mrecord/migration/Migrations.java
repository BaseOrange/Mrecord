package com.dcz.mrecord.migration;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.springframework.core.io.Resource;
import org.springframework.core.io.support.PathMatchingResourcePatternResolver;

/**
 * schema 迁移清单（MR-00A）。
 *
 * <p>与 Rust 端 {@code src/migration/mod.rs} 使用同一套版本号与文件命名，启动时扫描
 * {@code classpath:db/migration/V{n}__描述.sql}，按版本号升序执行。SQL 全部放在独立文件中，
 * 新增迁移只需新增 SQL 文件，无需修改 Java 代码。</p>
 *
 * <p>命名要求：版本号从 {@link #BASELINE_VERSION} + 1 开始、连续递增；1 是基线，对应
 * {@code schema.sql}，不要提供 {@code V1} 文件。</p>
 */
public final class Migrations {

    /**
     * 基线版本：v2.2.1 及更早版本创建的数据库，在补齐金额列类型后统一视为该版本。
     */
    public static final int BASELINE_VERSION = 1;

    /** 迁移文件命名：V{版本号}__{描述}.sql。 */
    private static final Pattern VERSIONED_FILE = Pattern.compile("^V(\\d+)__(.+)\\.sql$");

    /**
     * 基线之后的全部迁移，按版本号升序排列且连续。
     *
     * <p>当前处于基线 v1，没有待执行的迁移；新增迁移时把 SQL 文件放入
     * {@code src/main/resources/db/migration/} 即可。</p>
     */
    public static final List<Migration> ALL = load();

    /**
     * 程序支持的最新 schema 版本，等于 {@link #ALL} 中最大版本号；没有迁移时等于基线版本。
     */
    public static final int LATEST_VERSION =
            ALL.isEmpty() ? BASELINE_VERSION : ALL.get(ALL.size() - 1).version();

    private Migrations() {
    }

    private static List<Migration> load() {
        Resource[] resources;
        try {
            resources = new PathMatchingResourcePatternResolver()
                    .getResources("classpath*:db/migration/V*__*.sql");
        } catch (IOException e) {
            throw new IllegalStateException("扫描 schema 迁移脚本失败", e);
        }

        List<Migration> migrations = new ArrayList<>();
        for (Resource resource : resources) {
            String filename = resource.getFilename();
            if (filename == null) {
                continue;
            }
            Matcher matcher = VERSIONED_FILE.matcher(filename);
            if (!matcher.matches()) {
                continue;
            }
            int version = Integer.parseInt(matcher.group(1));
            if (version <= BASELINE_VERSION) {
                throw new IllegalStateException("迁移版本号必须从 " + (BASELINE_VERSION + 1)
                        + " 开始（" + BASELINE_VERSION + " 是基线）：" + filename);
            }
            migrations.add(new Migration(version, resource));
        }

        migrations.sort(Comparator.comparingInt(Migration::version));
        for (int index = 0; index < migrations.size(); index++) {
            int expected = BASELINE_VERSION + 1 + index;
            if (migrations.get(index).version() != expected) {
                throw new IllegalStateException("迁移版本号必须从 " + (BASELINE_VERSION + 1)
                        + " 开始连续递增：期望 V" + expected + "__*.sql，实际为 "
                        + migrations.get(index).resource().getFilename());
            }
        }
        return List.copyOf(migrations);
    }
}
