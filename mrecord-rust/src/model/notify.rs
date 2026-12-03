//! 用户通知渠道配置 DTO
//!
//! 对应 Java: 暂无（Java 冻结版不实现 MR-04）。前端 `api/modules/notify.ts`
//! 的类型与本文件一一对应，字段统一 camelCase。
//!
//! 配置存储：`SYS_USER_NOTIFY.MR_CONFIG`（JSON）。接口返回时敏感字段脱敏为
//! `******`，保存时收到 `******` 表示沿用旧值。

use serde::{Deserialize, Serialize};

/// 脱敏占位符。
pub const MASK: &str = "******";

/// 全部通知渠道配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct NotifyConfig {
    /// Bark（iOS 推送）
    pub bark: BarkConfig,
    /// ntfy（自托管/公共推送）
    pub ntfy: NtfyConfig,
    /// 企业微信群机器人
    pub wecom: WecomConfig,
    /// 飞书群机器人
    pub feishu: FeishuConfig,
    /// Telegram Bot
    pub telegram: TelegramConfig,
    /// 通用 Webhook
    pub webhook: WebhookConfig,
}

/// Bark 配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct BarkConfig {
    /// 是否启用
    pub enabled: bool,
    /// Bark 设备 key
    pub device_key: String,
    /// Bark 服务地址；为空时使用 `https://api.day.app`
    pub server_url: Option<String>,
}

/// ntfy 配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct NtfyConfig {
    /// 是否启用
    pub enabled: bool,
    /// 服务地址；为空时使用 `https://ntfy.sh`
    pub server_url: Option<String>,
    /// 主题名
    pub topic: String,
    /// 访问令牌（可选，私有主题）
    pub token: Option<String>,
}

/// 企业微信群机器人配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WecomConfig {
    /// 是否启用
    pub enabled: bool,
    /// 群机器人 Webhook 地址
    pub webhook_url: String,
}

/// 飞书群机器人配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct FeishuConfig {
    /// 是否启用
    pub enabled: bool,
    /// 群机器人 Webhook 地址
    pub webhook_url: String,
    /// 签名校验密钥（可选）
    pub secret: Option<String>,
}

/// Telegram 配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TelegramConfig {
    /// 是否启用
    pub enabled: bool,
    /// Bot token，形如 `123456:ABC-DEF`
    pub bot_token: String,
    /// 聊天 ID（用户/群/频道）
    pub chat_id: String,
}

/// 通用 Webhook 配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WebhookConfig {
    /// 是否启用
    pub enabled: bool,
    /// 接收地址
    pub url: String,
    /// HMAC-SHA256 签名密钥（可选，写入 `X-Mrecord-Signature`）
    pub secret: Option<String>,
}

/// 单个渠道的测试结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyTestResult {
    /// 渠道名称
    pub channel: String,
    /// 是否成功
    pub ok: bool,
    /// 结果说明（不含密钥）
    pub message: String,
}
