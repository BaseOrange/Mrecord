-- MR-04 用户通知渠道配置。
--
-- 每个用户一行；MR_CONFIG 保存各渠道的 JSON 配置（Bark / ntfy / 企业微信 /
-- 飞书 / Telegram / 通用 Webhook）。密钥字段在接口层脱敏，数据库明文保存，
-- 与 email 配置一致；数据库文件本身已由管理员备份功能保护。
CREATE TABLE IF NOT EXISTS SYS_USER_NOTIFY (
    MR_USER_ID TEXT PRIMARY KEY,
    MR_CONFIG TEXT NOT NULL DEFAULT '{}',
    MR_UPDATE_TIME TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
