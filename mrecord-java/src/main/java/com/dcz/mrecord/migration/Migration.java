package com.dcz.mrecord.migration;

import org.springframework.core.io.Resource;

/**
 * 一条 schema 版本迁移。
 *
 * <p>对应 Rust 端 {@code src/migration/mod.rs} 的 {@code Migration} 结构体：
 * 目标版本号 + 在事务内执行的 SQL 脚本。</p>
 *
 * @param version  迁移完成后的 schema 版本号
 * @param resource SQL 脚本资源（生产环境为 classpath 下的 {@code db/migration/V{n}__*.sql}）
 */
public record Migration(int version, Resource resource) {
}
