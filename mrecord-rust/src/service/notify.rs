//! 用户通知渠道（MR-04）
//!
//! 支持 Bark、ntfy、企业微信群机器人、飞书群机器人、Telegram Bot 与通用
//! Webhook。邮件是默认渠道，本模块只负责“额外渠道”；没有配置任何渠道时，
//! 月度提醒/年度总结/导出完成的行为与之前完全一致。
//!
//! 对应 Java: 暂无（Java 冻结在 v2.2.x）。Java 后续若补，可按
//! `NotifyConfig` 的字段结构复用同一份 JSON。
//!
//! 安全约定：
//! - 接口返回敏感字段时脱敏为 [`MASK`]；保存时收到该值表示沿用旧值；
//! - 测试接口只回传渠道名/成功与否/简短说明，不回传密钥或完整响应；
//! - 发送失败只记日志，不影响邮件与定时任务主流程。

use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sea_orm::{ActiveModelTrait, DbErr, EntityTrait, Set};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::common::http_client::HttpRequest;
use crate::entity::sys_user_notify::{ActiveModel, Entity};
use crate::model::notify::{
    BarkConfig, FeishuConfig, MASK, NotifyConfig, NotifyTestResult, NtfyConfig, TelegramConfig,
    WebhookConfig, WecomConfig,
};

type HmacSha256 = Hmac<Sha256>;

/// 单个渠道发送超时（由 HTTP 客户端统一控制，这里仅用于测试提示）。
const CHANNEL_TIMEOUT: Duration = Duration::from_secs(12);

/// 通知内容。
pub struct Notification<'a> {
    /// 标题
    pub title: &'a str,
    /// 正文
    pub body: &'a str,
}

impl Notification<'_> {
    /// 合并成纯文本（各渠道格式不同，由渠道自行裁剪）。
    fn text(&self) -> String {
        if self.title.is_empty() {
            self.body.to_string()
        } else {
            format!("{}\n{}", self.title, self.body)
        }
    }
}

/// 渠道发送器。
#[async_trait]
pub trait Notifier: Send + Sync {
    /// 渠道显示名。
    fn name(&self) -> &'static str;

    /// 发送一条通知。
    async fn send(&self, notification: &Notification<'_>) -> Result<(), String>;
}

/// 渠道构建结果（用于测试接口逐渠道返回错误）。
pub struct ChannelAttempt {
    /// 渠道名
    pub name: &'static str,
    /// 构建结果
    pub notifier: Result<Box<dyn Notifier>, String>,
}

/// 读取用户配置；不存在或 JSON 损坏时返回默认值（全部关闭）。
pub async fn load_config(db: &sea_orm::DatabaseConnection, user_id: &str) -> NotifyConfig {
    match Entity::find_by_id(user_id.to_string()).one(db).await {
        Ok(Some(model)) => serde_json::from_str(&model.config).unwrap_or_else(|error| {
            tracing::warn!(user_id, %error, "用户通知配置解析失败，按全部关闭处理");
            NotifyConfig::default()
        }),
        Ok(None) => NotifyConfig::default(),
        Err(error) => {
            tracing::warn!(user_id, %error, "读取用户通知配置失败，按全部关闭处理");
            NotifyConfig::default()
        }
    }
}

/// 保存用户配置（upsert）。
pub async fn save_config(
    db: &sea_orm::DatabaseConnection,
    user_id: &str,
    config: &NotifyConfig,
) -> Result<(), DbErr> {
    let serialized = serde_json::to_string(config)
        .map_err(|error| DbErr::Custom(format!("通知配置序列化失败: {error}")))?;
    let now = Utc::now().naive_utc();
    match Entity::find_by_id(user_id.to_string()).one(db).await? {
        Some(existing) => {
            let mut active: ActiveModel = existing.into();
            active.config = Set(serialized);
            active.update_time = Set(Some(now));
            active.update(db).await?;
        }
        None => {
            ActiveModel {
                user_id: Set(user_id.to_string()),
                config: Set(serialized),
                update_time: Set(Some(now)),
            }
            .insert(db)
            .await?;
        }
    }
    Ok(())
}

/// 返回脱敏后的配置（用于 `query` 接口）。
pub fn masked(config: &NotifyConfig) -> NotifyConfig {
    let mut masked = config.clone();
    if !masked.bark.device_key.is_empty() {
        masked.bark.device_key = MASK.to_string();
    }
    if masked
        .bark
        .server_url
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        masked.bark.server_url = Some(MASK.to_string());
    }
    if masked
        .ntfy
        .token
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        masked.ntfy.token = Some(MASK.to_string());
    }
    if masked
        .ntfy
        .server_url
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        masked.ntfy.server_url = Some(MASK.to_string());
    }
    if !masked.wecom.webhook_url.is_empty() {
        masked.wecom.webhook_url = MASK.to_string();
    }
    if !masked.feishu.webhook_url.is_empty() {
        masked.feishu.webhook_url = MASK.to_string();
    }
    if masked
        .feishu
        .secret
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        masked.feishu.secret = Some(MASK.to_string());
    }
    if !masked.telegram.bot_token.is_empty() {
        masked.telegram.bot_token = MASK.to_string();
    }
    if !masked.webhook.url.is_empty() {
        masked.webhook.url = MASK.to_string();
    }
    if masked
        .webhook
        .secret
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        masked.webhook.secret = Some(MASK.to_string());
    }
    masked
}

/// 保存前合并脱敏值：`******` 沿用旧值，空串表示清空。
pub fn merge_masked(incoming: &NotifyConfig, existing: &NotifyConfig) -> NotifyConfig {
    NotifyConfig {
        bark: BarkConfig {
            enabled: incoming.bark.enabled,
            device_key: merge_text(&incoming.bark.device_key, &existing.bark.device_key),
            server_url: merge_optional(
                incoming.bark.server_url.as_deref(),
                existing.bark.server_url.as_deref(),
            ),
        },
        ntfy: NtfyConfig {
            enabled: incoming.ntfy.enabled,
            server_url: merge_optional(
                incoming.ntfy.server_url.as_deref(),
                existing.ntfy.server_url.as_deref(),
            ),
            topic: incoming.ntfy.topic.trim().to_string(),
            token: merge_optional(
                incoming.ntfy.token.as_deref(),
                existing.ntfy.token.as_deref(),
            ),
        },
        wecom: WecomConfig {
            enabled: incoming.wecom.enabled,
            webhook_url: merge_text(&incoming.wecom.webhook_url, &existing.wecom.webhook_url),
        },
        feishu: FeishuConfig {
            enabled: incoming.feishu.enabled,
            webhook_url: merge_text(&incoming.feishu.webhook_url, &existing.feishu.webhook_url),
            secret: merge_optional(
                incoming.feishu.secret.as_deref(),
                existing.feishu.secret.as_deref(),
            ),
        },
        telegram: TelegramConfig {
            enabled: incoming.telegram.enabled,
            bot_token: merge_text(&incoming.telegram.bot_token, &existing.telegram.bot_token),
            chat_id: incoming.telegram.chat_id.trim().to_string(),
        },
        webhook: WebhookConfig {
            enabled: incoming.webhook.enabled,
            url: merge_text(&incoming.webhook.url, &existing.webhook.url),
            secret: merge_optional(
                incoming.webhook.secret.as_deref(),
                existing.webhook.secret.as_deref(),
            ),
        },
    }
}

/// 文本字段合并。
fn merge_text(incoming: &str, existing: &str) -> String {
    let value = incoming.trim();
    if value == MASK {
        existing.to_string()
    } else {
        value.to_string()
    }
}

/// 可选字段合并：None 沿用旧值；`******` 沿用旧值；空串清空。
fn merge_optional(incoming: Option<&str>, existing: Option<&str>) -> Option<String> {
    match incoming.map(str::trim) {
        None => existing.map(str::to_string),
        Some(MASK) => existing.map(str::to_string),
        Some("") => None,
        Some(value) => Some(value.to_string()),
    }
}

/// 校验配置；错误信息面向用户，不含密钥。
pub fn validate_config(config: &NotifyConfig) -> Result<(), String> {
    if config.bark.enabled {
        require_non_empty("Bark 设备 key", &config.bark.device_key)?;
        ensure_no_control("Bark 设备 key", &config.bark.device_key)?;
        validate_optional_url("Bark 服务地址", config.bark.server_url.as_deref())?;
    }
    if config.ntfy.enabled {
        let topic = config.ntfy.topic.trim();
        if topic.is_empty() {
            return Err("ntfy 主题不能为空".to_string());
        }
        if topic.len() > 64
            || !topic
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        {
            return Err("ntfy 主题只能包含字母、数字、下划线和短横线（最多 64 字符），例如 mrecord-reminder".to_string());
        }
        validate_optional_url("ntfy 服务地址", config.ntfy.server_url.as_deref())?;
        if let Some(token) = config
            .ntfy
            .token
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            ensure_no_control("ntfy 访问令牌", token)?;
        }
    }
    if config.wecom.enabled {
        require_non_empty("企业微信 Webhook 地址", &config.wecom.webhook_url)?;
        validate_http_url("企业微信 Webhook 地址", &config.wecom.webhook_url)?;
    }
    if config.feishu.enabled {
        require_non_empty("飞书 Webhook 地址", &config.feishu.webhook_url)?;
        validate_http_url("飞书 Webhook 地址", &config.feishu.webhook_url)?;
        if let Some(secret) = config
            .feishu
            .secret
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            ensure_no_control("飞书签名密钥", secret)?;
        }
    }
    if config.telegram.enabled {
        require_non_empty("Telegram Bot Token", &config.telegram.bot_token)?;
        require_non_empty("Telegram Chat ID", &config.telegram.chat_id)?;
        ensure_no_control("Telegram Bot Token", &config.telegram.bot_token)?;
        ensure_no_control("Telegram Chat ID", &config.telegram.chat_id)?;
    }
    if config.webhook.enabled {
        require_non_empty("Webhook 地址", &config.webhook.url)?;
        validate_http_url("Webhook 地址", &config.webhook.url)?;
        if let Some(secret) = config
            .webhook
            .secret
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            ensure_no_control("Webhook 签名密钥", secret)?;
        }
    }
    Ok(())
}

fn require_non_empty(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        Err(format!("{label}不能为空"))
    } else {
        Ok(())
    }
}

fn validate_optional_url(label: &str, value: Option<&str>) -> Result<(), String> {
    match value.map(str::trim) {
        Some(value) if !value.is_empty() => validate_http_url(label, value),
        _ => Ok(()),
    }
}

fn validate_http_url(label: &str, value: &str) -> Result<(), String> {
    crate::common::http_client::validate_http_url(value)
        .map(|_| ())
        .map_err(|error| format!("{label}不正确：{error}"))
}

fn ensure_no_control(label: &str, value: &str) -> Result<(), String> {
    if value
        .chars()
        .any(|ch| ch == '\r' || ch == '\n' || ch == '\0')
    {
        Err(format!("{label}不能包含换行或控制字符"))
    } else {
        Ok(())
    }
}

/// 构建所有已启用渠道（未启用渠道不返回）。
pub fn build_channels(config: &NotifyConfig) -> Vec<ChannelAttempt> {
    let mut channels = Vec::new();
    if config.bark.enabled {
        channels.push(ChannelAttempt {
            name: "Bark",
            notifier: build_bark(&config.bark),
        });
    }
    if config.ntfy.enabled {
        channels.push(ChannelAttempt {
            name: "ntfy",
            notifier: build_ntfy(&config.ntfy),
        });
    }
    if config.wecom.enabled {
        channels.push(ChannelAttempt {
            name: "企业微信",
            notifier: build_wecom(&config.wecom),
        });
    }
    if config.feishu.enabled {
        channels.push(ChannelAttempt {
            name: "飞书",
            notifier: build_feishu(&config.feishu),
        });
    }
    if config.telegram.enabled {
        channels.push(ChannelAttempt {
            name: "Telegram",
            notifier: build_telegram(&config.telegram),
        });
    }
    if config.webhook.enabled {
        channels.push(ChannelAttempt {
            name: "Webhook",
            notifier: build_webhook(&config.webhook),
        });
    }
    channels
}

/// 向用户配置的所有已启用渠道推送；失败只记日志，不返回错误。
pub async fn dispatch(db: &sea_orm::DatabaseConnection, user_id: &str, title: &str, body: &str) {
    let config = load_config(db, user_id).await;
    let channels = build_channels(&config);
    if channels.is_empty() {
        return;
    }
    let notification = Notification { title, body };
    for channel in channels {
        match channel.notifier {
            Ok(notifier) => match notifier.send(&notification).await {
                Ok(()) => tracing::info!(user_id, channel = channel.name, "通知渠道发送成功"),
                Err(error) => {
                    tracing::warn!(user_id, channel = channel.name, %error, "通知渠道发送失败")
                }
            },
            Err(error) => {
                tracing::warn!(user_id, channel = channel.name, %error, "通知渠道配置无效，已跳过")
            }
        }
    }
}

/// 向所有已启用渠道发送测试消息，逐渠道返回结果。
pub async fn test_user(db: &sea_orm::DatabaseConnection, user_id: &str) -> Vec<NotifyTestResult> {
    let config = load_config(db, user_id).await;
    let channels = build_channels(&config);
    let notification = Notification {
        title: "Mrecord 通知测试",
        body: "这是一条来自 Mrecord 的测试通知，收到即表示渠道配置成功。",
    };
    let mut results = Vec::with_capacity(channels.len());
    for channel in channels {
        let (ok, message) = match channel.notifier {
            Ok(notifier) => {
                match tokio::time::timeout(CHANNEL_TIMEOUT, notifier.send(&notification)).await {
                    Ok(Ok(())) => (true, "发送成功".to_string()),
                    Ok(Err(error)) => (false, error),
                    Err(_) => (false, "发送超时".to_string()),
                }
            }
            Err(error) => (false, error),
        };
        results.push(NotifyTestResult {
            channel: channel.name.to_string(),
            ok,
            message,
        });
    }
    results
}

fn build_bark(config: &BarkConfig) -> Result<Box<dyn Notifier>, String> {
    let server = config
        .server_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("https://api.day.app");
    let url = format!("{}/push", server.trim_end_matches('/'));
    let device_key = config.device_key.trim().to_string();
    if device_key.is_empty() {
        return Err("Bark 设备 key 不能为空".to_string());
    }
    Ok(Box::new(BarkNotifier { url, device_key }))
}

fn build_ntfy(config: &NtfyConfig) -> Result<Box<dyn Notifier>, String> {
    let server = config
        .server_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("https://ntfy.sh");
    let topic = config.topic.trim();
    if topic.is_empty() {
        return Err("ntfy 主题不能为空".to_string());
    }
    Ok(Box::new(NtfyNotifier {
        url: format!("{}/{}", server.trim_end_matches('/'), topic),
        token: config
            .token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    }))
}

fn build_wecom(config: &WecomConfig) -> Result<Box<dyn Notifier>, String> {
    let url = config.webhook_url.trim().to_string();
    if url.is_empty() {
        return Err("企业微信 Webhook 地址不能为空".to_string());
    }
    Ok(Box::new(WecomNotifier { url }))
}

fn build_feishu(config: &FeishuConfig) -> Result<Box<dyn Notifier>, String> {
    let url = config.webhook_url.trim().to_string();
    if url.is_empty() {
        return Err("飞书 Webhook 地址不能为空".to_string());
    }
    Ok(Box::new(FeishuNotifier {
        url,
        secret: config
            .secret
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    }))
}

fn build_telegram(config: &TelegramConfig) -> Result<Box<dyn Notifier>, String> {
    let token = config.bot_token.trim();
    let chat_id = config.chat_id.trim();
    if token.is_empty() {
        return Err("Telegram Bot Token 不能为空".to_string());
    }
    if chat_id.is_empty() {
        return Err("Telegram Chat ID 不能为空".to_string());
    }
    Ok(Box::new(TelegramNotifier {
        url: format!("https://api.telegram.org/bot{token}/sendMessage"),
        chat_id: chat_id.to_string(),
    }))
}

fn build_webhook(config: &WebhookConfig) -> Result<Box<dyn Notifier>, String> {
    let url = config.url.trim().to_string();
    if url.is_empty() {
        return Err("Webhook 地址不能为空".to_string());
    }
    Ok(Box::new(GenericWebhookNotifier {
        url,
        secret: config
            .secret
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    }))
}

struct BarkNotifier {
    url: String,
    device_key: String,
}

#[async_trait]
impl Notifier for BarkNotifier {
    fn name(&self) -> &'static str {
        "Bark"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let body = json!({
            "title": notification.title,
            "body": notification.body,
            "device_key": self.device_key,
        });
        // 只要 HTTP 是 2xx 就视为成功；Bark 不同部署的响应体字段并不统一。
        let _ = post_json(&self.url, &body).await?;
        Ok(())
    }
}

struct NtfyNotifier {
    url: String,
    token: Option<String>,
}

#[async_trait]
impl Notifier for NtfyNotifier {
    fn name(&self) -> &'static str {
        "ntfy"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let title = notification.title.replace(['\r', '\n'], " ");
        let mut request =
            HttpRequest::post_text(&self.url, notification.text()).header("Title", title);
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = crate::common::http_client::post_json(&request).await?;
        let _ = response;
        Ok(())
    }
}

struct WecomNotifier {
    url: String,
}

#[async_trait]
impl Notifier for WecomNotifier {
    fn name(&self) -> &'static str {
        "企业微信"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let body = json!({
            "msgtype": "text",
            "text": { "content": notification.text() },
        });
        let response = post_json(&self.url, &body).await?;
        ensure_business_success("企业微信", &response, "errcode", "errmsg")
    }
}

struct FeishuNotifier {
    url: String,
    secret: Option<String>,
}

#[async_trait]
impl Notifier for FeishuNotifier {
    fn name(&self) -> &'static str {
        "飞书"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let mut body = json!({
            "msg_type": "text",
            "content": { "text": notification.text() },
        });
        if let Some(secret) = &self.secret {
            let timestamp = Utc::now().timestamp();
            body["timestamp"] = json!(timestamp.to_string());
            body["sign"] = json!(feishu_sign(timestamp, secret));
        }
        let response = post_json(&self.url, &body).await?;
        ensure_business_success("飞书", &response, "code", "msg")
    }
}

struct TelegramNotifier {
    url: String,
    chat_id: String,
}

#[async_trait]
impl Notifier for TelegramNotifier {
    fn name(&self) -> &'static str {
        "Telegram"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let body = json!({
            "chat_id": self.chat_id,
            "text": notification.text(),
            "disable_web_page_preview": true,
        });
        let response = post_json(&self.url, &body).await?;
        let parsed: Value = serde_json::from_str(&response)
            .map_err(|_| format!("Telegram 返回非 JSON: {}", truncate(&response, 200)))?;
        if parsed.get("ok").and_then(Value::as_bool) != Some(true) {
            let description = parsed
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("未知错误");
            return Err(format!("Telegram 发送失败: {description}"));
        }
        Ok(())
    }
}

struct GenericWebhookNotifier {
    url: String,
    secret: Option<String>,
}

#[async_trait]
impl Notifier for GenericWebhookNotifier {
    fn name(&self) -> &'static str {
        "Webhook"
    }

    async fn send(&self, notification: &Notification<'_>) -> Result<(), String> {
        let body = json!({
            "title": notification.title,
            "body": notification.body,
            "timestamp": Utc::now().to_rfc3339(),
        })
        .to_string();
        let mut request = HttpRequest::post_json(&self.url, body.clone());
        if let Some(secret) = &self.secret {
            request = request.header(
                "X-Mrecord-Signature",
                format!("sha256={}", hmac_sha256_hex(secret, &body)),
            );
        }
        let response = crate::common::http_client::post_json(&request).await?;
        let _ = response;
        Ok(())
    }
}

async fn post_json(url: &str, body: &Value) -> Result<String, String> {
    let request = HttpRequest::post_json(url, body.to_string());
    crate::common::http_client::post_json(&request).await
}

fn ensure_business_success(
    channel: &str,
    response: &str,
    code_field: &str,
    message_field: &str,
) -> Result<(), String> {
    let parsed: Value = serde_json::from_str(response)
        .map_err(|_| format!("{channel} 返回非 JSON: {}", truncate(response, 200)))?;
    let code = parsed.get(code_field).and_then(Value::as_i64).unwrap_or(0);
    if code != 0 {
        let message = parsed
            .get(message_field)
            .and_then(Value::as_str)
            .unwrap_or("未知错误");
        return Err(format!("{channel} 返回错误码 {code}: {message}"));
    }
    Ok(())
}

/// 飞书签名：`Base64(HMAC-SHA256(key="{timestamp}\n{secret}", message=""))`。
pub fn feishu_sign(timestamp: i64, secret: &str) -> String {
    let key = format!("{timestamp}\n{secret}");
    let mut mac = HmacSha256::new_from_slice(key.as_bytes()).expect("HMAC 可以接受任意长度的 key");
    mac.update(b"");
    BASE64.encode(mac.finalize().into_bytes())
}

/// 通用 Webhook 签名：HMAC-SHA256 十六进制。
pub fn hmac_sha256_hex(secret: &str, message: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC 可以接受任意长度的 key");
    mac.update(message.as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> NotifyConfig {
        NotifyConfig {
            bark: BarkConfig {
                enabled: true,
                device_key: "device-key".to_string(),
                server_url: Some("https://api.day.app".to_string()),
            },
            ntfy: NtfyConfig {
                enabled: true,
                server_url: Some("https://ntfy.sh".to_string()),
                topic: "mrecord-test".to_string(),
                token: Some("tk_secret".to_string()),
            },
            wecom: WecomConfig {
                enabled: true,
                webhook_url: "https://qyapi.weixin.qq.com/cgi-bin/webhook/send?key=abc".to_string(),
            },
            feishu: FeishuConfig {
                enabled: true,
                webhook_url: "https://open.feishu.cn/open-apis/bot/v2/hook/token".to_string(),
                secret: Some("test-secret".to_string()),
            },
            telegram: TelegramConfig {
                enabled: true,
                bot_token: "123456:ABC-DEF".to_string(),
                chat_id: "10001".to_string(),
            },
            webhook: WebhookConfig {
                enabled: true,
                url: "https://example.com/hook".to_string(),
                secret: Some("hook-secret".to_string()),
            },
        }
    }

    #[test]
    fn masks_all_secret_fields() {
        let masked = masked(&sample_config());
        assert_eq!(masked.bark.device_key, MASK);
        assert_eq!(masked.ntfy.token.as_deref(), Some(MASK));
        assert_eq!(masked.wecom.webhook_url, MASK);
        assert_eq!(masked.feishu.webhook_url, MASK);
        assert_eq!(masked.feishu.secret.as_deref(), Some(MASK));
        assert_eq!(masked.telegram.bot_token, MASK);
        assert_eq!(masked.webhook.url, MASK);
        assert_eq!(masked.webhook.secret.as_deref(), Some(MASK));
    }

    #[test]
    fn masked_values_keep_existing_on_save() {
        let existing = sample_config();
        let incoming = masked(&existing);
        let merged = merge_masked(&incoming, &existing);
        assert_eq!(merged, existing);
    }

    #[test]
    fn empty_value_clears_secret() {
        let existing = sample_config();
        let mut incoming = masked(&existing);
        incoming.webhook.secret = Some(String::new());
        let merged = merge_masked(&incoming, &existing);
        assert_eq!(merged.webhook.secret, None);
    }

    #[test]
    fn rejects_invalid_enabled_channel() {
        let mut config = NotifyConfig::default();
        config.webhook.enabled = true;
        config.webhook.url = "ftp://example.com".to_string();
        assert!(validate_config(&config).is_err());
    }

    #[test]
    fn accepts_valid_config() {
        assert!(validate_config(&sample_config()).is_ok());
    }

    #[test]
    fn feishu_signature_matches_official_vector() {
        assert_eq!(
            feishu_sign(1234567890, "test-secret"),
            "qCaOcLimil1ehZl6GzN2CUL6wgdt4onZPxvw8V+3TzA="
        );
    }

    #[test]
    fn hmac_hex_is_stable() {
        assert_eq!(
            hmac_sha256_hex("key", "message"),
            "6e9ef29b75fffc5b7abae527d58fdadb2fe42e7219011976917343065f58ed4a"
        );
    }
}
