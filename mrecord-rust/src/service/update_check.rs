//! 版本更新检查服务（MR-18）
//!
//! 对应产品需求：管理员在后台触发检查，Rust 后端请求 GitHub Releases
//! `latest`，把结果缓存到 `SYS_CONFIG`，24 小时内不重复请求。检查失败不
//! 影响启动与使用，只把错误展示给管理员。
//!
//! 隐私/网络约束：
//! - 只在管理员主动检查时发起请求，不在启动阶段请求；
//! - 3 秒超时，失败静默降级为缓存结果 + 错误提示；
//! - `update.enabled=0` 时完全不发起请求。

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

use crate::{
    entity::sys_config::{Column as ConfigCol, Entity as ConfigEntity},
    error::AppError,
    service::sys_config::upsert_config,
};

/// GitHub 仓库（与 README / 前端诊断面板一致）
const GITHUB_REPO: &str = "BaseOrange/Mrecord";
/// 配置项：是否允许检查（1 开启，0 关闭）
const KEY_ENABLED: &str = "update.enabled";
/// 配置项：最近一次成功检查结果 JSON
const KEY_CACHE: &str = "update.cache";
/// 缓存有效期：24 小时
pub const CACHE_TTL_SECS: i64 = 24 * 60 * 60;
/// 网络超时：3 秒
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

/// 最近一次成功检查的缓存
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCache {
    /// 最新版本号（保留 release tag，如 `v2.3.0`）
    pub latest_version: String,
    /// Release 页面地址
    pub release_url: String,
    /// GitHub 发布时间（ISO 8601）
    pub published_at: Option<String>,
    /// 检查时间（Unix 秒）
    pub checked_at: i64,
}

/// 更新检查状态（管理后台 / 诊断面板共用）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    /// 当前程序版本（`CARGO_PKG_VERSION`）
    pub current_version: String,
    /// 最新版本（无缓存时为 None）
    pub latest_version: Option<String>,
    /// 是否有比当前更新的稳定版本
    pub update_available: bool,
    /// Release 页面地址
    pub release_url: Option<String>,
    /// 上次成功检查时间（本地时间字符串）
    pub checked_at: Option<String>,
    /// 是否允许检查
    pub enabled: bool,
    /// 本次检查失败原因（成功时为 None）
    pub error: Option<String>,
}

/// GitHub Release 响应（只取需要的字段）
#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    published_at: Option<String>,
}

/// 查询缓存的更新状态（不发起网络请求），供诊断面板与页面初始化使用
pub async fn status(db: &DatabaseConnection) -> Result<UpdateStatus, AppError> {
    let enabled = is_enabled(db).await?;
    let cache = read_cache(db).await?;
    Ok(build_status(cache, enabled, None))
}

/// 检查更新；`force=false` 时 24 小时内直接返回缓存
pub async fn check(db: &DatabaseConnection, force: bool) -> Result<UpdateStatus, AppError> {
    let enabled = is_enabled(db).await?;
    if !enabled {
        let cache = read_cache(db).await?;
        return Ok(build_status(cache, false, None));
    }

    let cache = read_cache(db).await?;
    if !force && cache.as_ref().is_some_and(cache_is_fresh) {
        return Ok(build_status(cache, true, None));
    }

    match fetch_latest_release().await {
        Ok(release) => {
            let checked_at = Utc::now().timestamp();
            let latest = UpdateCache {
                latest_version: release.tag_name,
                release_url: release.html_url,
                published_at: release.published_at,
                checked_at,
            };
            if let Ok(json) = serde_json::to_string(&latest) {
                upsert_config(db, KEY_CACHE, &json).await?;
            }
            Ok(build_status(Some(latest), true, None))
        }
        Err(message) => {
            // 失败不覆盖旧缓存：断网时仍展示上一次成功结果
            Ok(build_status(cache, true, Some(message)))
        }
    }
}

/// 修改检查开关
pub async fn set_enabled(db: &DatabaseConnection, enabled: bool) -> Result<UpdateStatus, AppError> {
    upsert_config(db, KEY_ENABLED, if enabled { "1" } else { "0" }).await?;
    status(db).await
}

async fn is_enabled(db: &DatabaseConnection) -> Result<bool, AppError> {
    let value = read_config(db, KEY_ENABLED).await?;
    Ok(value.as_deref() != Some("0"))
}

async fn read_config(db: &DatabaseConnection, key: &str) -> Result<Option<String>, AppError> {
    let row = ConfigEntity::find()
        .filter(ConfigCol::Key.eq(key))
        .filter(ConfigCol::IsDeleted.eq(0))
        .one(db)
        .await?;
    Ok(row.map(|item| item.value))
}

async fn read_cache(db: &DatabaseConnection) -> Result<Option<UpdateCache>, AppError> {
    let Some(raw) = read_config(db, KEY_CACHE).await? else {
        return Ok(None);
    };
    Ok(serde_json::from_str(&raw).ok())
}

fn build_status(cache: Option<UpdateCache>, enabled: bool, error: Option<String>) -> UpdateStatus {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let update_available = cache
        .as_ref()
        .is_some_and(|item| is_newer(&item.latest_version, &current_version));
    UpdateStatus {
        current_version,
        latest_version: cache.as_ref().map(|item| item.latest_version.clone()),
        update_available,
        release_url: cache.as_ref().map(|item| item.release_url.clone()),
        checked_at: cache
            .as_ref()
            .and_then(|item| format_checked_at(item.checked_at)),
        enabled,
        error,
    }
}

fn cache_is_fresh(cache: &UpdateCache) -> bool {
    let now = Utc::now().timestamp();
    now.saturating_sub(cache.checked_at) < CACHE_TTL_SECS
}

fn format_checked_at(timestamp: i64) -> Option<String> {
    DateTime::from_timestamp(timestamp, 0).map(|time| {
        time.with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    })
}

/// 版本比较：解析 `vMAJOR.MINOR.PATCH`（允许不带 v），忽略预发布后缀
fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let core = raw.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

async fn fetch_latest_release() -> Result<GithubRelease, String> {
    let path = format!("/repos/{GITHUB_REPO}/releases/latest");
    let body = tokio::time::timeout(REQUEST_TIMEOUT, https_get("api.github.com", &path))
        .await
        .map_err(|_| "请求 GitHub 超时（3 秒）".to_string())??;
    serde_json::from_str(&body).map_err(|error| format!("解析 GitHub 响应失败: {error}"))
}

/// 最小 HTTPS GET 实现：直接基于 tokio-rustls，避免引入完整 HTTP 客户端依赖。
async fn https_get(host: &str, path: &str) -> Result<String, String> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));

    let tcp = TcpStream::connect((host, 443))
        .await
        .map_err(|error| format!("连接 GitHub 失败: {error}"))?;
    let server_name = ServerName::try_from(host.to_string())
        .map_err(|error| format!("无效的 TLS 服务器名: {error}"))?;
    let mut stream = connector
        .connect(server_name, tcp)
        .await
        .map_err(|error| format!("TLS 握手失败: {error}"))?;

    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: mrecord-rust\r\nAccept: application/vnd.github+json\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|error| format!("发送请求失败: {error}"))?;
    stream
        .flush()
        .await
        .map_err(|error| format!("发送请求失败: {error}"))?;

    let mut buffer = Vec::new();
    stream
        .read_to_end(&mut buffer)
        .await
        .map_err(|error| format!("读取响应失败: {error}"))?;
    parse_http_response(&buffer)
}

/// 解析 HTTP/1.1 响应（支持 Content-Length 与 chunked）
fn parse_http_response(buffer: &[u8]) -> Result<String, String> {
    let header_end =
        find_subslice(buffer, b"\r\n\r\n").ok_or_else(|| "GitHub 响应缺少 HTTP 头".to_string())?;
    let head = String::from_utf8_lossy(&buffer[..header_end]);
    let status_line = head.lines().next().unwrap_or_default();
    if !status_line.contains(" 200 ") {
        return Err(format!("GitHub 返回非 200 状态: {status_line}"));
    }
    let headers = head.to_ascii_lowercase();
    let body = &buffer[header_end + 4..];
    if headers.contains("transfer-encoding: chunked") {
        decode_chunked(body)
    } else {
        Ok(String::from_utf8_lossy(body).into_owned())
    }
}

fn decode_chunked(mut body: &[u8]) -> Result<String, String> {
    let mut result = Vec::new();
    loop {
        let line_end =
            find_subslice(body, b"\r\n").ok_or_else(|| "chunked 响应缺少分块长度".to_string())?;
        let size_line = String::from_utf8_lossy(&body[..line_end]);
        let size_text = size_line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|error| format!("非法 chunk 长度 {size_text}: {error}"))?;
        body = &body[line_end + 2..];
        if size == 0 {
            break;
        }
        if body.len() < size {
            return Err("chunked 响应体不完整".to_string());
        }
        result.extend_from_slice(&body[..size]);
        body = &body[size..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    Ok(String::from_utf8_lossy(&result).into_owned())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_with_and_without_prefix() {
        assert!(is_newer("v2.3.0", "2.2.1"));
        assert!(is_newer("2.2.2", "v2.2.1"));
        assert!(!is_newer("v2.2.1", "2.2.1"));
        assert!(!is_newer("v2.2.0", "2.2.1"));
        assert!(!is_newer("not-a-version", "2.2.1"));
    }

    #[test]
    fn ignores_prerelease_suffix_when_comparing() {
        assert!(is_newer("v2.3.0-beta.1", "2.2.1"));
        assert_eq!(parse_version("v2.3.0-beta.1"), Some((2, 3, 0)));
    }

    #[test]
    fn cache_freshness_uses_24_hours() {
        let now = Utc::now().timestamp();
        let fresh = UpdateCache {
            checked_at: now - 60,
            ..Default::default()
        };
        let stale = UpdateCache {
            checked_at: now - CACHE_TTL_SECS - 1,
            ..Default::default()
        };
        assert!(cache_is_fresh(&fresh));
        assert!(!cache_is_fresh(&stale));
    }

    #[test]
    fn parses_content_length_http_response() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(parse_http_response(raw).unwrap(), "{}");
    }

    #[test]
    fn parses_chunked_http_response() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n";
        assert_eq!(parse_http_response(raw).unwrap(), "{}");
        assert!(parse_http_response(b"HTTP/1.1 404 Not Found\r\n\r\n").is_err());
    }
}
