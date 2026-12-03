//! 静态资源构建守卫
//!
//! 前端产物 `static/` 由 `mrecord-vue` 的 `yarn build` 生成（vite `outDir` 指向
//! 本目录），且被 `.gitignore` 忽略，克隆仓库后默认不存在。而
//! [`static_files`] 模块通过 `include_dir!` 在**编译期**把整个 `static/` 内嵌
//! 进二进制——目录若缺失，编译会直接失败。
//!
//! 本脚本在 `static/index.html` 缺失时自动生成一份占位页并打印 `cargo:warning`：
//! - `cargo check` / `cargo test` 在未构建前端的情况下仍可正常通过；
//! - 占位页是肉眼可见的「前端未构建」提示，不会被误当作成品页面发布。
//!
//! 生产与容器构建都会先执行前端构建（见 Dockerfile builder 阶段），占位页
//! 永远不会进入正式制品。

use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 未设置");
    let static_dir = Path::new(&manifest_dir).join("static");
    let index = static_dir.join("index.html");

    if !index.exists() {
        std::fs::create_dir_all(&static_dir).expect("创建 static/ 目录失败");
        std::fs::write(&index, STUB_INDEX_HTML).expect("写入占位 index.html 失败");
        println!("cargo:warning=未检测到前端构建产物 static/index.html，已生成占位页。");
        println!(
            "cargo:warning=请在 mrecord-vue 目录执行 `yarn build`（vite outDir 指向 mrecord-rust/static）后再发布，"
        );
        println!(
            "cargo:warning=否则二进制只会提供占位页，`cargo run` 打开的是「前端未构建」提示。"
        );
    }

    // 前端重新构建后必须重新编译本 crate 才能重新内嵌
    println!("cargo:rerun-if-changed=static");

    // ==================== 诊断信息所需的编译期元数据 ====================
    // `handler::diagnostic` 通过 `env!` 读取这两项，随二进制固化，运行时不可伪造。
    // 获取失败时给 "unknown"，绝不阻断构建（交叉编译环境可能没有 rustc 在 PATH）。
    println!(
        "cargo:rustc-env=RUSTC_VERSION={}",
        rustc_version().unwrap_or_else(|| "unknown".to_string())
    );
    println!(
        "cargo:rustc-env=BUILD_TIME={}",
        chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    );

    generate_migration_registry(Path::new(&manifest_dir));
}

/// 扫描 `migrations/V{n}__描述.sql`，生成 `$OUT_DIR/migrations.rs`。
///
/// 生成的文件只包含「版本号 → `include_str!`」的注册表，SQL 全部留在独立文件中；
/// 新增迁移只需新增 SQL 文件，无需改动 Rust 代码。文件名约定：
/// `V{版本号}__{描述}.sql`，版本号从 2 开始、连续递增（1 是基线，对应 schema.sql）。
fn generate_migration_registry(manifest_dir: &Path) {
    let migrations_dir = manifest_dir.join("migrations");
    println!("cargo:rerun-if-changed=migrations");

    let mut migrations: Vec<(i64, PathBuf)> = Vec::new();
    if migrations_dir.is_dir() {
        for entry in std::fs::read_dir(&migrations_dir).expect("读取 migrations/ 目录失败") {
            let path = entry.expect("读取 migrations/ 目录项失败").path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("sql") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("迁移文件名必须是合法 UTF-8");
            let Some(version) = parse_migration_version(file_name) else {
                panic!("迁移文件命名不符合 V{{n}}__描述.sql：{file_name}");
            };
            if version < 2 {
                panic!("迁移版本号必须从 2 开始（1 是基线）：{file_name}");
            }
            migrations.push((version, path));
        }
    }

    migrations.sort_by_key(|(version, _)| *version);
    for (index, (version, path)) in migrations.iter().enumerate() {
        let expected = 2 + index as i64;
        if *version != expected {
            panic!(
                "迁移版本号必须从 2 开始连续递增：期望 V{expected}__*.sql，实际为 {}",
                path.display()
            );
        }
    }

    let latest_version = migrations.last().map(|(version, _)| *version).unwrap_or(1);

    let mut generated = String::new();
    generated.push_str("// 由 build.rs 根据 migrations/V{n}__描述.sql 自动生成，请勿手改。\n");
    generated.push_str("pub static MIGRATIONS: &[Migration] = &[\n");
    for (version, path) in &migrations {
        let path = path.to_string_lossy();
        generated.push_str(&format!(
            "    Migration {{ version: {version}, sql: include_str!({path:?}) }},\n"
        ));
    }
    generated.push_str("];\n");
    generated.push_str(&format!(
        "pub const LATEST_VERSION: i64 = {latest_version};\n"
    ));

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR 未设置");
    std::fs::write(Path::new(&out_dir).join("migrations.rs"), generated)
        .expect("写入 migrations.rs 失败");
}

/// 从 `V{n}__描述.sql` 中解析版本号。
fn parse_migration_version(file_name: &str) -> Option<i64> {
    let rest = file_name.strip_prefix('V')?;
    let (version, description) = rest.split_once("__")?;
    if description.is_empty() || !description.ends_with(".sql") {
        return None;
    }
    version.parse().ok()
}

/// 获取工具链版本字符串（`rustc --version` 的首行输出）
fn rustc_version() -> Option<String> {
    let output = std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()?
        .lines()
        .next()
        .map(|line| line.trim().to_string())
}

/// 占位首页：一眼可见的「前端未构建」提示页
const STUB_INDEX_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Mrecord-Rust｜前端未构建</title>
    <style>
        body {
            font-family: -apple-system, "Segoe UI", Roboto, "PingFang SC", "Microsoft YaHei", sans-serif;
            display: flex; align-items: center; justify-content: center;
            min-height: 100vh; margin: 0;
            background: #f5f5f5; color: #333;
        }
        .card {
            max-width: 560px; padding: 40px; border-radius: 12px;
            background: #fff; box-shadow: 0 2px 12px rgba(0, 0, 0, .08);
        }
        h1 { font-size: 20px; margin: 0 0 12px; }
        p { line-height: 1.7; margin: 8px 0; color: #666; }
        code {
            display: inline-block; padding: 2px 8px; border-radius: 6px;
            background: #f0f0f0; font-size: 14px;
        }
        .warn { color: #d48806; font-weight: 600; }
    </style>
</head>
<body>
    <div class="card">
        <h1>⚠️ 前端尚未构建</h1>
        <p>这是由 <code>build.rs</code> 自动生成的占位页——后端二进制内嵌的
            <code>static/</code> 目录中没有真实前端产物。</p>
        <p>请在 <code>mrecord-vue</code> 目录执行：</p>
        <p><code>yarn install &amp;&amp; yarn build</code></p>
        <p>（vite 的 <code>outDir</code> 已指向 <code>../mrecord-rust/static</code>）</p>
        <p>然后重新 <code>cargo build</code> / <code>cargo run</code>。</p>
        <p class="warn">正式制品（含 Docker 镜像）不应出现本页面。</p>
    </div>
</body>
</html>
"#;
