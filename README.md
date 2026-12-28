<p align="center">
  <img src="README/logo1.png" alt="Mrecord" width="128" height="128">
</p>


<h1 align="center">Mrecord 月衡</h1>

<p align="center">
  <strong>每月快照账簿、资产负债全景浏览 & 同比环比智能分析平台</strong><br/>
  <a href="https://mr.660066.xyz"><strong>访问 Mrecord</strong></a>
</p>


<p align="center">
  一套前端 + Rust 主后端（Java 版维护模式）+ SQLite 的快照式月度记账服务。<br/>
  多用户、多账簿、账簿共享、年度报告、环比同比数据分析、CSV 历史导入、一键导出、多通道提醒（邮件 + Bark/ntfy/企业微信/飞书/Telegram/Webhook）<br/>
  支持 Docker / 飞牛 fnOS / 单二进制自托管，数据只留在自己手里。
</p>


<p align="center">
  <a href="https://github.com/BaseOrange/Mrecord/releases"><img alt="Release" src="https://img.shields.io/github/v/release/BaseOrange/Mrecord?style=for-the-badge"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/License-MIT-green?style=for-the-badge"></a>
  <a href="https://github.com/deepseek-ai/deepseek-harness"><img alt="powered by dsh" width="121" height="20" src="https://img.shields.io/badge/powered_by-dsh-4D6BFE?style=flat-square&logo=deepseek&logoColor=white"></a>
</p>


---

[![Mrecord 主界面](README/promotion.png)](README/promotion.png)

---

# 目录 <!-- omit in toc -->

- [Mrecord 是什么](#mrecord-是什么)
- [为什么是 Mrecord](#为什么是-mrecord)
- [功能特性](#功能特性)
- [界面预览](#界面预览)
- [双后端架构](#双后端架构)
- [部署指南](#部署指南)
- [构建与打包](#构建与打包)
- [项目结构](#项目结构)
- [技术栈](#技术栈)
- [版本升级与迁移](#版本升级与迁移)
- [参与贡献](#参与贡献)
- [贡献者](#贡献者)
- [开源协议](#开源协议)
- [Star 历史](#star-历史)

---

<a name="mrecord-是什么"></a>

# Mrecord是什么

**Mrecord**是一款主打月度账户快照的极简记账App，告别繁琐流水记录，专为需要轻松管理个人及家庭财务、精准掌握资产状况的用户设计，以每月余额为核心，让财务管理更高效、更省心。

- **Mrecord 是便捷的月度账户快照工具**，打破传统流水记账的繁琐模式，每月只需记录各账户的资产、负债余额，无需逐笔录入收支，3秒即可完成月度财务盘点，省时又省力，让记账不再成为负担。
- **Mrecord 是专业的财务数据分析助手**
  ，基于每月记录的账户余额数据，自动生成直观的财务分析报告，清晰呈现资产负债变化趋势、收支结构占比，帮你快速洞察财务状况，轻松掌握财富流向，为消费规划和理财决策提供参考依据。
- **Mrecord 支持灵活的数据导出功能**，可将月度账户余额、财务分析结果一键导出备份，支持多种导出格式，方便你随时留存数据、跨设备查看或与其他财务工具联动，实现数据自主掌控，无需担心数据丢失或迁移不便。
- **Mrecord 支持贴心的每月提醒功能**，可自定义月度记账提醒时间，到点自动推送通知，帮你养成定期记录账户余额的习惯，避免遗漏，确保每一期财务数据完整，让财务管理更具规律性和连贯性，彻底告别忘记记账的烦恼。
- **Mrecord 不是传统流水记账工具**，它以“月度余额快照”为核心，不强调逐笔收支记录，专注于资产负债的定期盘点与数据分析，让你跳出繁琐记账，聚焦核心财务状况，轻松实现财务可视化管理。

---

<a name="为什么是-mrecord"></a>

# 为什么是 Mrecord

Mrecord 是你的专属月度财务管理助手，告别繁琐，轻松管控资产负债：

- **月度快照核心** —— 无需逐笔录入，每月仅记各账户资产负债余额，快速完成财务盘点。
- **多维度数据管理** —— 账户分类、清晰视图+搜索拖拽，资产状况一目了然。
- **贴心辅助功能** —— 支持数据导出备份，搭配每月记账提醒，避免遗漏。

---

<a name="功能特性"></a>

# 功能特性

### 👤 用户体系

- **注册 / 登录 / 邮箱激活 / 找回密码 / 修改密码 / 注销账户** —— 完整的账号生命周期，邮件令牌全程闭环。
- **多用户数据隔离** —— 每个用户只能看到自己的账簿，以及被明确共享给自己的账簿。
- **账簿共享（v2.4）** —— 账簿所有者可按邮箱邀请已注册用户加入，分配「可编辑 / 只读」角色；成员可共同查看统计与记录，写操作在接口层按角色拦截，成员增减与角色变更写入操作日志。
- **管理员体系** —— 内置管理后台，可管理用户、查看操作审计日志、配置站点与邮件服务、检查版本更新，以及备份 / 恢复数据库。

### 🗂️ 账簿与模板项

- **多账本支持** —— 可创建多个独立账本，分类管理不同场景财务（如个人、家庭、备用金等），清晰区分，互不干扰。
- **自定义模板项** —— 每个账本可定义资产 / 负债 / 仅记录三类条目，自带图标与排序，支持拖拽调整，记账时按模板逐项填写即可。
- **账户归档** —— 销户、换卡的账户可归档，从新月份表单里隐藏，历史月份、统计与导出不受影响；模板页可随时恢复。

### 📸 月度快照记账

- **按月记录各账户余额** —— 告别逐笔流水，一个月份只存一份余额快照，自动汇总当月总资产、总负债与净资产。
- **上月余额自动带入** —— 切到一个尚无记录的月份时，自动沿用上一个自然月的余额，只需修改本月变动的账户，并提供「清空重填」。
- **异常金额二次确认** —— 保存前对比上月值：绝对差额 > 1000 且变化幅度 > 30%，或上月非 0、本月清为 0，都会弹出确认框，避免多敲一个 0。

### 📊 数据分析统计

- **数据统计模块** —— 基于每月账户余额数据，自动完成数据分析，清晰呈现资产负债变化趋势，助力精准掌握财务状况。
- **环比 / 同比** —— 自动计算本月相对上月、以及相对去年同期的变动百分比，数值口径与精度与 Java 版完全对齐。
- **趋势图表** —— 首页仪表盘 + 账簿维度统计页，Chart.js 渲染资产趋势。
- **年度报告（v2.4）** —— 独立报告页汇总全年 12 个月净资产曲线、资产负债对比、同比、最佳 / 最差月份、年度备注与账簿拆分；支持 A4 打印 / 保存 PDF、Canvas 分享长图（含站点二维码），年度总结邮件可直达对应年份报告。

### 📁 数据导出

- **异步导出任务** —— 提交导出请求后后台生成 Excel，任务列表可查进度，完成后邮件附件送达。
- **批量 / 自定义导出** —— 支持导出单个账簿或用户全部账簿（一个账簿一个 Sheet），灵活备份，数据管理更自主。

### 📥 历史数据导入

- **CSV 一键导入** —— 老用户不必手敲历史月份：按当前账簿模板生成 CSV 空表，填好后上传，前端本地解析并预览。
- **字段映射与校验** —— CSV 账户名可映射到现有模板项或直接新建；逐行提示缺月份、重复行、非法金额与未知账户。
- **冲突策略可选** —— 「跳过已有月份」或「覆盖已有月份」；后端在单事务内完成校验、建项与写明细，失败整体回滚。

### 💾 数据备份与恢复

- **管理员全量备份** —— 管理中心「数据备份」页可一键下载当前数据库，也可下载历史自动备份。
- **上传恢复** —— 上传 `.db` 文件后校验文件头、完整性、必需表、schema 版本与迁移校验和，通过后自动备份当前库并写入待恢复文件，重启生效。
- **每日自动备份** —— 启动 10 分钟后首次执行，之后每 24 小时一次，默认保留最近 7 份，写入 `backups/`；文件名带时间戳与版本号。
- **误操作兜底** —— 恢复失败或文件非法时保留原库；每次恢复前自动生成 `pre-restore-*` 快照。

### 🔐 隐私与安全

- **金额默认隐藏** —— 首页 / 统计 / 账簿等一级页面金额默认显示为 `¥ ••••`，顶栏眼睛图标随时切换；每次启动 / 刷新都从隐藏开始，不持久化。
- **密钥脱敏** —— 通知渠道的设备 key、token、Webhook 地址与签名密钥在接口返回中统一脱敏，保存时 `******` 表示沿用旧值。
- **登录态统一处理** —— 业务码 `11003`（登录过期）与 HTTP 401 统一清理本地状态并跳回登录页，并发请求只提示一次。

### 📧 提醒与通知

- **月度记账提醒** —— 自定义提醒日期，到点自动推送提醒邮件，避免遗漏。
- **多渠道推送** —— 邮件之外可配置 Bark、ntfy、企业微信群机器人、飞书群机器人、Telegram Bot 与通用 Webhook；支持逐渠道「发送测试」，密钥脱敏返回。
- **年度财务总结** —— 每个财务年度伊始，自动汇总上一年度资产变动并发送总结邮件，邮件内可直接打开当年年度报告。
- **全链路邮件** —— 注册欢迎、账号激活、密码重置、导出完成，均走统一邮件模板。

---

<a name="界面预览"></a>

# 界面预览

| 首页 | 统计 | 账簿 |
|:---:|:---:|:---:|
| ![首页](README/screenshots/desktop/01-home.png) | ![统计](README/screenshots/desktop/02-stats.png) | ![账簿](README/screenshots/desktop/04-books.png) |

| 移动端首页 | 账簿详情 | 我的 |
|:---:|:---:|:---:|
| ![移动端首页](README/screenshots/mobile/01-home.png) | ![账簿详情](README/screenshots/mobile/03-book-stats.png) | ![我的](README/screenshots/mobile/05-profile.png) |

> 截图使用演示数据；金额默认隐藏，图中的数字仅用于展示。

---

<a name="双后端架构"></a>

# 双后端架构

Mrecord 后端有 **Rust 主开发版**与 **Java 维护版**两套实现，共用同一个前端（`mrecord-vue`）与同一份 SQLite 表结构；v2.2.x 数据互相兼容，可按需选择：

|              | Rust 版（当前推荐）                                | Java 版                                         |
|--------------|------------------------------------------------|-------------------------------------------------|
| **状态**     | 唯一主开发线，v2.3+ 新功能只在此实现              | 冻结在 v2.2.1，维护模式：仅安全与数据兼容修复          |
| **技术栈**   | axum 0.8 + sea-orm 2 + tokio                   | Spring Boot 4.1 + MyBatis-Flex 1.11              |
| **默认端口** | `2333`（`MRECORD_PORT` 可改）                     | `2333`                                          |
| **数据目录** | `./data.db` + `./exports/` + `./backups/`      | `./data/mrecord.db`                             |
| **前端嵌入** | **编译期**内嵌进二进制（`include_dir!`），单文件部署 | 作为 classpath 静态资源打包进 jar                     |
| **运行依赖** | 无（musl 静态链接单二进制，开箱即用）                    | 需 JDK 17                                        |
| **构建工具** | Cargo / Docker 多阶段构建                        | Maven / Docker                                  |

> 两版后端的 API 前缀均为 `/api/v2`，且**统一使用 POST**（含查询类接口），返回体均为 `{ code, message, data }`，前端无需为后端版本做任何适配。
>
> v2.2.x 及之前的表结构保持一致（表名 / 列名大写命名），同一份 SQLite 数据库可直接沿用。Rust 版 v2.3.0 起引入版本化 schema 迁移（v2.3.0 为版本 3，v2.4.0 起为版本 4），冻结的 Java 版会按版本检查拒绝打开升级后的库，这是预期行为。
>
> **Java 版进入维护模式（2026-12）**：v2.3 起不再同步新功能，仅修复安全漏洞与数据兼容问题；日常使用建议选择 Rust 版。

---

<a name="部署指南"></a>

# 部署指南

Mrecord 是一个**自托管 Web 服务**，前端已内嵌进后端，部署后在浏览器打开对应地址即可使用；数据库是单个 SQLite 文件，备份就是复制文件。以下按推荐程度给出四种方式。

## 方式一：Docker 部署 Rust 版（推荐）

单二进制、无运行时依赖、前端已内嵌，是最省心的独立部署方式。

```bash
# 1. 构建前端（vite outDir 已指向 ../mrecord-rust/static/）
git clone https://github.com/BaseOrange/Mrecord.git
cd Mrecord/mrecord-vue
yarn install && yarn build

# 2. 构建镜像（多阶段：依赖缓存 → 编译 → alpine 瘦身）
cd ../mrecord-rust
docker build -t mrecord-rust .

# 3. 运行容器：映射 2333 端口，命名数据卷持久化 data.db / exports/ / backups/
docker volume create mrecord-data-rs
docker run -d -p 2333:2333 -v mrecord-data-rs:/app --name mrecord-rust mrecord-rust
```

> ⚠️ **必须先执行第 1 步**：`static/` 由前端构建生成且被 `.gitignore` 忽略，克隆后不存在；Dockerfile 会把它 `COPY` 进构建上下文并内嵌进二进制，目录缺失时构建会失败。

> ⚠️ **数据卷请使用命名卷**（如 `mrecord-data-rs`）。二进制位于 `/app` 下，命名卷首次挂载时 Docker 会自动把 `/app` 内容复制进卷；若直接把**空主机目录**绑定挂载到 `/app`，会遮盖二进制导致容器无法启动（确需主机目录挂载时，需先把镜像内 `/app` 的文件拷入主机目录）。

镜像支持的环境变量：

| 环境变量                | 说明                                          | 默认值          |
|-------------------|---------------------------------------------|--------------|
| `MRECORD_HOST`    | 监听地址（容器内必须为 `0.0.0.0`，镜像已默认设置）                | `127.0.0.1`  |
| `MRECORD_PORT`    | 监听端口（与 Java 版统一为 `2333`）                | `2333`       |
| `MRECORD_STATIC_DIR` | 设为磁盘路径可切回运行时读盘，在不重编译后端的前提下热替换前端               | 未设置（用内嵌资源）       |
| `MRECORD_GATEWAY_SOCKET` | 飞牛 fnOS 统一网关模式：监听该 Unix socket 而非 TCP（不占任何宿主机端口） | 未设置（TCP 模式） |
| `MRECORD_GATEWAY_PREFIX` | 飞牛 fnOS 统一网关模式：路由挂到该前缀下（如 `/app/mrecord-fnos`） | 未设置 |
| `MRECORD_DB_PATH` | SQLite 数据库文件路径（备份 / 恢复跟随此路径） | `data.db` |
| `MRECORD_BACKUP_DIR` | 备份目录                        | `backups` |
| `MRECORD_BACKUP_RETENTION` | 自动备份保留份数（最小 1）          | `7` |
| `RUST_LOG`        | 日志级别，如 `mrecord_rust=info`；排查请求日志用 `debug`   | 镜像内置默认值       |

## 方式二：飞牛 fnOS 应用（NAS 推荐）

在 fnOS 应用中心手动安装对应架构的 `.fpk`：

| 架构 | 安装包 |
| --- | --- |
| x86_64 | `mrecord-fnos-2.4.0-x86.fpk` |
| aarch64 | `mrecord-fnos-2.4.0-arm.fpk` |

- 安装包从 [GitHub Releases](https://github.com/BaseOrange/Mrecord/releases) 下载，已带开发者签名；本地打包产出的是 `mrecord-fnos-x86.fpk` / `-arm.fpk`，发版时按版本号重命名。
- 使用 fnOS 统一网关（`/app/mrecord-fnos`），**不占用宿主机端口**，可与 Docker 版同时运行、数据互不影响。
- 数据保存在「应用文件 → `mrecord-fnos` → `data` → `data.db`」；升级只替换程序，不会主动改动数据库。
- 装错架构会在安装阶段报错；升级前建议先复制一份 `data.db`。

打包流程、网关注册与升级细节见 [`mrecord-fnos/README.md`](mrecord-fnos/README.md)。

## 方式三：预编译单二进制（Linux）

从 [Releases](https://github.com/BaseOrange/Mrecord/releases) 下载对应架构的 musl 静态二进制（2.3.0 起提供）：

```bash
# x86_64；aarch64 设备用 mrecord-rust-2.4.0-aarch64-musl
chmod +x mrecord-rust-2.4.0-x86_64-musl

# 仅本机访问（默认 127.0.0.1:2333）
./mrecord-rust-2.4.0-x86_64-musl

# 局域网 / 公网访问
MRECORD_HOST=0.0.0.0 ./mrecord-rust-2.4.0-x86_64-musl
```

前端已内嵌，运行目录下会自动生成 `data.db`、`exports/` 与 `backups/`。下载页附 `sha256sums.txt`，可用 `shasum -a 256 -c sha256sums.txt` 校验。

## 方式四：Java 版（维护模式，v2.2.1）

Java 版冻结在 v2.2.1，仅建议已部署 Java 版的用户继续使用；v2.3+ 新功能不会同步。

```bash
cd Mrecord/mrecord-java
mvn clean install          # 产物：target/mrecord-2.2.1.jar
java -jar target/mrecord-2.2.1.jar     # http://localhost:2333

# 或 Docker（构建上下文为项目根目录）
cd ..
docker build -t mrecord -f dockerfile .
docker run -d -p 2333:2333 -v ./mrecord-data:/app/data --name mrecord mrecord
```

数据库位于 `./data/mrecord.db`（容器内 `/app/data`）。被 Rust v2.3+ 升级过的库（schema 版本 ≥ 3），Java 版会拒绝启动。

## 前置条件

- **Docker 部署**：Docker 20+（Rust 版需能访问 Docker Hub 拉取 `rust:alpine` / `alpine` 基础镜像）
- **源码构建**：Node.js 20.19+（Vite 8 要求）、Rust 1.85+（edition 2024）；Java 版另需 JDK 17
- **打包 fnOS / 单二进制**：`cargo-zigbuild`、`zig`、`fnpack`（>= 1.3.3，仅打 fpk 时需要）
- macOS、Windows 10+ 或 Linux

---

<a name="构建与打包"></a>

# 构建与打包

## 前端（两个后端共用）

```bash
cd Mrecord/mrecord-vue

# 安装依赖
yarn install

# 开发模式启动（/api 代理到 http://127.0.0.1:2333，见 .env.development）
yarn dev

# 生产构建（产物直接输出到 ../mrecord-rust/static/）
yarn build

# 类型检查
yarn typecheck
```

> 前端产物**同时**是两个后端的输入：Rust 版经 `include_dir!` 在编译期内嵌，Java 版则需将构建产物放入 `mrecord-java/src/main/resources/static/`（仓库已提交一份构建好的产物）。

> 前端调试日志（如 `[MR-SAVE]`）默认只在开发环境输出；生产排查时在浏览器控制台执行 `localStorage.setItem('MRECORD_DEBUG', '1')` 并刷新即可打开，排查完执行 `localStorage.removeItem('MRECORD_DEBUG')` 关闭。

## Rust 后端

> 前端产物在**编译期**内嵌进 Rust 二进制（`include_dir!`），因此构建后端前必须先构建前端：

```bash
# 1. 构建前端（vite 的 outDir 已指向 ../mrecord-rust/static/）
cd Mrecord/mrecord-vue
yarn install && yarn build

# 2. 构建 / 运行后端（static/ 已内嵌，运行时不再依赖该目录与 cwd）
cd ../mrecord-rust
cargo run               # 开发模式，http://127.0.0.1:2333
cargo build --release   # 生产构建
```

若跳过第 1 步，`build.rs` 会生成「前端未构建」占位页并打印 `cargo:warning`（不影响
`cargo check` / `cargo test`）。设置环境变量 `MRECORD_STATIC_DIR=/path/to/static`
可切回运行时读盘，在不重编译后端的前提下替换前端。

数据库在首次启动时自动由 `schema.sql` 建表，并按 `migrations/` 顺序执行版本化迁移，无需手动操作；删除 `data.db` 即可重置（同时会丢失全部数据）。

## 单二进制与 fnOS 安装包

Rust 版可交叉编译为 Linux musl 静态二进制：

```bash
cd Mrecord/mrecord-rust
cargo install cargo-zigbuild

cargo zigbuild --release --target x86_64-unknown-linux-musl
# aarch64 设备：--target aarch64-unknown-linux-musl
```

飞牛 fnOS 安装包由 `mrecord-fnos/scripts/build.sh` 一键产出（x86 / arm 两个签名 fpk，自动处理网关前缀）：

```bash
cd Mrecord/mrecord-fnos
./scripts/build.sh              # 双架构全流程
./scripts/build.sh x86_64       # 只出 x86 包
./scripts/build.sh --nosign     # 本地调试，不签名
```

> 打包依赖 `cargo-zigbuild`、`zig`、`fnpack`（>= 1.3.3），脚本会先构建网关版前端、再交叉编译两个 musl 二进制，最后恢复 `static/` 为默认构建；细节见 [`mrecord-fnos/README.md`](mrecord-fnos/README.md)。

> ⚠️ 前端与邮件模板均为**编译期内嵌**，必须先 `yarn build` 再编译 Rust；网关版与默认 base 版前端不可混用，否则会出现资源 404。

## Java 后端

```bash
cd Mrecord/mrecord-java

# 安装依赖并打包（需 JDK 17 环境；Java 版冻结在 2.2.1）
mvn clean install          # 产物：target/mrecord-2.2.1.jar

# 本地运行
java -jar target/mrecord-2.2.1.jar     # http://localhost:2333
```

数据库表结构在启动时由 `spring.sql.init` 自动执行 `schema.sql` 初始化，无需手动建表；Java 版不包含 v2.3+ 的新表与新列，被 Rust 版升级过的库（schema 版本高于 1）会被拒绝打开。

---

<a name="项目结构"></a>

# 项目结构

```
Mrecord/
├── README.md                       # 项目主文档
├── LICENSE                         # MIT 开源协议
├── dockerfile                      # Java 版容器构建文件（v2.2.1）
├── manifest                        # fnOS 安装包描述模板（版本号随发版同步）
├── .gitignore                      # Git 忽略规则
├── README/                         # 文档资源（README 引用的图片统一放这里）
│   ├── logo1.png
│   ├── promotion.png
│   └── screenshots/                # 界面预览截图（desktop / mobile）
├── docs/                           # 个人路线图（TODO.md，不入库）
├── screenshots/                    # 其余界面截图与营销素材（未被 README 引用）
├── release-assets/                 # 本地发布产物聚合目录（gitignore）
│
├── mrecord-rust/                   # 后端 - Rust 版（axum + sea-orm 2，唯一主开发线）
│   ├── Cargo.toml                  # Rust 工程配置（edition 2024，版本 2.4.0）
│   ├── Cargo.lock                  # 依赖锁定文件
│   ├── Dockerfile                  # 多阶段构建（rust:alpine 编译 → alpine 运行）
│   ├── build.rs                    # 静态资源守卫 + 编译期扫描迁移目录
│   ├── schema.sql                  # v1 基线建表脚本（include_str! 内嵌）
│   ├── migrations/                 # 版本化迁移 V2–V4（启动时按序执行并校验 SHA-256）
│   ├── rustfmt.toml                # 代码格式配置
│   ├── resources/mail/             # 邮件模板（注册 / 激活 / 提醒 / 导出 / 年度总结 …）
│   ├── static/                     # 前端构建产物（include_dir! 内嵌，gitignore）
│   ├── backups/                    # 运行时自动备份（gitignore）
│   └── src/
│       ├── main.rs                 # 入口（恢复待还原库 → 建库 → 迁移 → 路由 → 监听）
│       ├── db.rs                   # SQLite 连接、schema 初始化、金额列类型补丁
│       ├── migration/              # 迁移执行器、版本校验与校验和
│       ├── config.rs               # 安全配置（JWT 密钥 / 过期时长，从 SYS_CONFIG 加载）
│       ├── error.rs                # AppError：统一错误响应
│       ├── static_files.rs         # 静态资源托管（内嵌 / MRECORD_STATIC_DIR 覆盖）
│       ├── router/ handler/        # 路由表（/api/v2）与请求处理器
│       ├── service/                # 业务逻辑 + 定时任务（提醒 / 年度总结 / 备份 / 导出）
│       ├── model/ entity/          # 请求响应 DTO 与 sea-orm 实体
│       ├── common/ constant/       # 统一响应体、金额序列化、常量枚举
│       └── middleware/ util/       # 审计中间件与 JWT / 令牌等工具
│
├── mrecord-java/                   # 后端 - Java 版（Spring Boot 4.1，冻结在 2.2.1）
│   ├── pom.xml
│   └── src/main/
│       ├── java/com/dcz/mrecord/   # controller / service / mapper / entity / task / util …
│       └── resources/
│           ├── application.yaml    # 主配置（端口 2333、SQLite、Druid）
│           ├── schema.sql          # 建表脚本（启动时自动执行）
│           ├── db/migration/       # 冻结线的兼容迁移
│           ├── mail/               # 邮件模板
│           ├── mapper/             # MyBatis XML 映射
│           └── static/             # 前端构建产物（classpath 静态资源）
│
├── mrecord-vue/                    # 前端应用（Vue 3 + TypeScript）
│   ├── package.json                # 依赖配置（版本 2.4.0）
│   ├── yarn.lock
│   ├── vite.config.ts              # outDir → ../mrecord-rust/static
│   ├── index.html / tsconfig*.json
│   ├── auto-imports.d.ts / components.d.ts
│   ├── .env / .env.development / .env.production
│   ├── doc/                        # 环境变量 / 快速参考 / 安全说明
│   ├── public/                     # 静态资源（不经过编译）
│   └── src/                        # api / assets / components / router / stores / types / utils / views
│
├── mrecord-fnos/                   # 飞牛 fnOS 打包（manifest / cmd / wizard / scripts/build.sh）
│   └── README.md                   # fnOS 打包、统一网关与升级说明
│
├── mrecord-sql/                    # 数据库脚本（历史归档）
│   ├── README.md                   # 脚本执行顺序说明
│   └── all/DDL/ddl.sql             # 全量建表脚本
│
└── mrecord-portal/                 # 静态门户 / 落地页
    ├── index.html                  # 门户首页
    ├── 404.html                    # 自定义 404 页面
    ├── logo.jpg
    └── xct.png
```

> 💡 Rust 版启动时会自动建表并按 `migrations/` 顺序迁移；Java 版由 `spring.sql.init` 执行 `schema.sql` 初始化。`mrecord-sql/` 仅作历史归档，日常无需手动执行。

---

<a name="技术栈"></a>

# 技术栈

| 分类                   | 技术                                                                 |
|----------------------|--------------------------------------------------------------------|
| 后端 Rust 版（主开发线）      | Rust (edition 2024)、axum 0.8、sea-orm 2、tokio、rust_xlsxwriter、lettre |
| 后端 Java 版（维护模式，2.2.1） | JDK 17、Spring Boot 4.1、MyBatis-Flex 1.11、Druid、jjwt 0.13、Apache Fesod 2.0 |
| 数据层                  | SQLite（WAL 模式）、版本化迁移（`mrecord-rust/migrations/`）                 |
| 前端技术栈                | Vue 3.5、TypeScript 6、Pinia 4、Vue Router 5、Varlet UI 3.20、Chart.js 4、Axios |
| 构建工具                 | Cargo、Maven 3.9、Vite 8（需 Node.js 20.19+）                              |
| 打包 / 部署              | Docker 多阶段构建、cargo-zigbuild（musl 单文件）、fnpack（飞牛 fnOS fpk）           |

---

<a name="版本升级与迁移"></a>

# 版本升级与迁移

- **数据库自动迁移**：Rust 版每次启动时先执行 `schema.sql`（v1 基线，幂等），再按版本号依次执行 `migrations/V{n}__*.sql`，并把版本与 SHA-256 校验和记录在 `SYS_MIGRATION`。迁移文件被篡改或缺失时服务拒绝启动，执行失败自动回滚事务。
- **升级步骤**：停止服务 → 替换二进制 / 安装包 → 重新启动（迁移自动完成）。库结构高于程序支持的 `schema` 版本时同样拒绝启动，请勿降级运行。
- **数据备份**：升级前建议在「设置 → 系统备份」手动备份一次；系统也会每 24 小时自动备份到 `backups/`（保留 7 份）。恢复操作写入待还原状态，重启后生效，原库会保留为 `pre-restore-*` 兜底。
- **版本检查**：设置页可检查 GitHub Releases 最新版本，结果缓存 24 小时，不自动下载升级。

---

<a name="参与贡献"></a>

# 参与贡献

欢迎贡献！请随时提交 Pull Request。

1. Fork 本仓库
2. 创建你的功能分支 (`git checkout -b feature/amazing-feature`)
3. 提交你的更改 (`git commit -m 'Add some amazing feature'`)
4. 推送到分支 (`git push origin feature/amazing-feature`)
5. 打开一个 Pull Request

> 📌 新功能请面向 **Rust 后端 + Vue 前端** 提交；Java 版仅接受安全修复与数据兼容性补丁。后端提交前请通过 `cargo fmt`、`cargo clippy` 与 `cargo test`，前端请通过 `yarn lint` 与 `yarn build`；数据库变更需新增 `migrations/V{n}__描述.sql`，不要修改已发布的迁移文件。

---

<a name="贡献者"></a>

# 贡献者

感谢所有参与贡献的人！

<a href="https://github.com/BaseOrange/Mrecord/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=BaseOrange/Mrecord" />
</a>

---

<a name="开源协议"></a>

# 开源协议

本项目采用 **MIT 协议** 开源 - 查看 [LICENSE](LICENSE) 文件了解详情。

---

<a name="star-历史"></a>

# Star 历史

<a href="https://star-history.com/#BaseOrange/Mrecord&Date">

 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=BaseOrange/Mrecord&type=Date&theme=dark" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=BaseOrange/Mrecord&type=Date" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=BaseOrange/Mrecord&type=Date" />
 </picture>
</a>



