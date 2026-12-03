//! 极简 HTTP 客户端（仅支持 POST JSON）
//!
//! MR-04 通知渠道需要访问 Bark / ntfy / 企业微信 / 飞书 / Telegram / 通用 Webhook。
//! 项目没有引入 reqwest（体积大、依赖树深），而是复用 MR-18 已验证的
//! tokio-rustls 方案：DNS → TCP → TLS(SNI) → HTTP/1.1 请求 → 解析响应。
//!
//! 安全约定：
//! - 只允许 http/https；
//! - 拒绝 URL 中携带 username/password（避免把凭据写进请求行/日志）；
//! - 不封锁内网地址：自托管 ntfy、局域网 Webhook 是合法用法；
//! - 不记录请求体与完整 URL（Webhook 地址本身可能就是凭据）。
//!
//! 对应 Java: 无直接对应类。Java 版本的通知渠道后续若实现，可复用
//! `java.net.http.HttpClient` 完成等价请求。

use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use url::Url;

use std::sync::Arc;

/// 单个 HTTP 请求的最长等待时间（连接 + TLS + 读写）。
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// 响应体上限，防止异常服务端返回超大内容占满内存。
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// 一次 POST 请求。
pub struct HttpRequest {
    /// 完整 URL，例如 `https://api.day.app/push`。
    pub url: String,
    /// 请求体。
    pub body: String,
    /// Content-Type。
    pub content_type: String,
    /// 额外请求头（例如 ntfy 的 Title、Authorization）。
    pub headers: Vec<(String, String)>,
}

impl HttpRequest {
    /// 构造 POST JSON 请求。
    pub fn post_json(url: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            body: body.into(),
            content_type: "application/json".to_string(),
            headers: Vec::new(),
        }
    }

    /// 构造 POST 纯文本请求（ntfy 使用）。
    pub fn post_text(url: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            body: body.into(),
            content_type: "text/plain; charset=utf-8".to_string(),
            headers: Vec::new(),
        }
    }

    /// 追加请求头。
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// 发送 POST JSON，返回响应体；非 2xx 返回错误。
pub async fn post_json(request: &HttpRequest) -> Result<String, String> {
    let url = validate_http_url(&request.url)?;
    let host = url
        .host_str()
        .ok_or_else(|| "URL 缺少主机名".to_string())?
        .to_string();
    let connect_host = host.trim_start_matches('[').trim_end_matches(']');
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "URL 缺少端口".to_string())?;
    let is_https = url.scheme() == "https";

    // 主机头：默认端口省略，IPv6 保留方括号。
    let host_header = match url.port() {
        Some(explicit) => format!("{host}:{explicit}"),
        None => host.clone(),
    };
    let path = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_string(),
    };

    let addrs = timeout(
        REQUEST_TIMEOUT,
        tokio::net::lookup_host((connect_host, port)),
    )
    .await
    .map_err(|_| format!("解析域名 {host} 超时"))?
    .map_err(|error| format!("解析域名 {host} 失败: {error}"))?
    .collect::<Vec<_>>();

    let mut last_error = format!("域名 {host} 没有可用地址");
    let mut tcp = None;
    for addr in addrs {
        match timeout(REQUEST_TIMEOUT, TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => {
                tcp = Some(stream);
                break;
            }
            Ok(Err(error)) => last_error = format!("连接 {host} 失败: {error}"),
            Err(_) => last_error = format!("连接 {host} 超时"),
        }
    }
    let tcp = tcp.ok_or(last_error)?;
    let _ = tcp.set_nodelay(true);

    if is_https {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(config));
        let server_name = ServerName::try_from(connect_host.to_string())
            .map_err(|error| format!("无效的 TLS 服务器名: {error}"))?;
        let stream = timeout(REQUEST_TIMEOUT, connector.connect(server_name, tcp))
            .await
            .map_err(|_| format!("TLS 握手 {host} 超时"))?
            .map_err(|error| format!("TLS 握手 {host} 失败: {error}"))?;
        let mut stream = stream;
        send_request(&mut stream, &host_header, &path, request).await
    } else {
        let mut stream = tcp;
        send_request(&mut stream, &host_header, &path, request).await
    }
}

/// 发送请求并读取完整响应（泛型覆盖 TLS/TCP 两种流）。
async fn send_request<S>(
    stream: &mut S,
    host: &str,
    path: &str,
    request: &HttpRequest,
) -> Result<String, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut headers = String::new();
    for (name, value) in &request.headers {
        headers.push_str(&format!("{name}: {value}\r\n"));
    }
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: mrecord/notify\r\n\
         Content-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{}",
        request.content_type,
        request.body.len(),
        request.body
    );
    timeout(REQUEST_TIMEOUT, stream.write_all(request.as_bytes()))
        .await
        .map_err(|_| "发送请求超时".to_string())?
        .map_err(|error| format!("发送请求失败: {error}"))?;
    timeout(REQUEST_TIMEOUT, stream.flush())
        .await
        .map_err(|_| "发送请求超时".to_string())?
        .map_err(|error| format!("发送请求失败: {error}"))?;

    let response = timeout(REQUEST_TIMEOUT, read_response(stream))
        .await
        .map_err(|_| "读取响应超时".to_string())??;
    parse_http_response(&response)
}

/// 读取到响应完整（Content-Length/chunked/连接关闭）或超限为止。
async fn read_response<S>(stream: &mut S) -> Result<Vec<u8>, String>
where
    S: AsyncRead + Unpin,
{
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = stream
            .read(&mut chunk)
            .await
            .map_err(|error| format!("读取响应失败: {error}"))?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > MAX_RESPONSE_BYTES {
            return Err("响应内容超过 1MB 上限".to_string());
        }
        if let Some(header_end) = find_subslice(&buffer, b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buffer[..header_end]).to_ascii_lowercase();
            let body = &buffer[header_end + 4..];
            if head.contains("transfer-encoding: chunked") {
                if decode_chunked(body).is_ok() {
                    break;
                }
            } else if let Some(length) = content_length(&head) {
                if body.len() >= length {
                    break;
                }
            }
            // 无 Content-Length 且非 chunked：依赖 Connection: close 读到 EOF。
        }
    }
    Ok(buffer)
}

/// 校验 URL，返回解析后的 `Url`。
pub fn validate_http_url(raw: &str) -> Result<Url, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("URL 不能为空".to_string());
    }
    if raw.len() > 2048 {
        return Err("URL 过长".to_string());
    }
    let url = Url::parse(raw).map_err(|error| format!("URL 格式不正确: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("仅支持 http/https 地址".to_string());
    }
    if url.host_str().is_none() {
        return Err("URL 缺少主机名".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URL 不能包含用户名或密码".to_string());
    }
    Ok(url)
}

/// 解析 HTTP/1.1 响应，返回 2xx 的响应体。
fn parse_http_response(buffer: &[u8]) -> Result<String, String> {
    let header_end =
        find_subslice(buffer, b"\r\n\r\n").ok_or_else(|| "响应缺少 HTTP 头".to_string())?;
    let head = String::from_utf8_lossy(&buffer[..header_end]);
    let status_line = head.lines().next().unwrap_or_default();
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| format!("无法解析 HTTP 状态行: {status_line}"))?;
    let body = &buffer[header_end + 4..];
    let lower = head.to_ascii_lowercase();
    let decoded = if lower.contains("transfer-encoding: chunked") {
        decode_chunked(body)?
    } else if let Some(length) = content_length(&lower) {
        String::from_utf8_lossy(&body[..body.len().min(length)]).into_owned()
    } else {
        String::from_utf8_lossy(body).into_owned()
    };
    if !(200..300).contains(&status_code) {
        let snippet: String = decoded.chars().take(300).collect();
        return Err(format!("HTTP {status_code}: {snippet}"));
    }
    Ok(decoded)
}

/// 读取 Content-Length；缺失或非法返回 None。
fn content_length(head_lower: &str) -> Option<usize> {
    head_lower.lines().find_map(|line| {
        line.strip_prefix("content-length:")?
            .trim()
            .parse::<usize>()
            .ok()
    })
}

/// 解码 chunked 响应体；未读到结束块时返回错误（调用方继续读）。
fn decode_chunked(mut body: &[u8]) -> Result<String, String> {
    let mut result = Vec::new();
    loop {
        let line_end =
            find_subslice(body, b"\r\n").ok_or_else(|| "chunked 缺少分块长度".to_string())?;
        let size_line = String::from_utf8_lossy(&body[..line_end]);
        let size_text = size_line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|error| format!("非法 chunk 长度 {size_text}: {error}"))?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(String::from_utf8_lossy(&result).into_owned());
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
}

/// 查找子串位置。
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_http_scheme() {
        assert!(validate_http_url("ftp://example.com").is_err());
        assert!(validate_http_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn rejects_userinfo() {
        assert!(validate_http_url("https://user:pass@example.com").is_err());
    }

    #[test]
    fn accepts_https_url() {
        let url = validate_http_url("https://api.day.app/push").unwrap();
        assert_eq!(url.host_str(), Some("api.day.app"));
    }

    #[test]
    fn parses_content_length_response() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        assert_eq!(parse_http_response(raw).unwrap(), "ok");
    }

    #[test]
    fn parses_chunked_response() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n";
        assert_eq!(parse_http_response(raw).unwrap(), "Wikipedia");
    }

    #[test]
    fn non_2xx_is_error() {
        let raw = b"HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\n\r\nbad";
        assert!(parse_http_response(raw).unwrap_err().contains("404"));
    }
}
