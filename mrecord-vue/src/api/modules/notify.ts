// 用户通知渠道配置（MR-04）
import {post} from '@/utils/request'

/** Bark 配置 */
export interface BarkConfig {
    enabled: boolean
    deviceKey: string
    serverUrl?: string
}

/** ntfy 配置 */
export interface NtfyConfig {
    enabled: boolean
    serverUrl?: string
    topic: string
    token?: string
}

/** 企业微信群机器人配置 */
export interface WecomConfig {
    enabled: boolean
    webhookUrl: string
}

/** 飞书群机器人配置 */
export interface FeishuConfig {
    enabled: boolean
    webhookUrl: string
    secret?: string
}

/** Telegram 配置 */
export interface TelegramConfig {
    enabled: boolean
    botToken: string
    chatId: string
}

/** 通用 Webhook 配置 */
export interface WebhookConfig {
    enabled: boolean
    url: string
    secret?: string
}

/** 全部通知渠道 */
export interface NotifyConfig {
    bark: BarkConfig
    ntfy: NtfyConfig
    wecom: WecomConfig
    feishu: FeishuConfig
    telegram: TelegramConfig
    webhook: WebhookConfig
}

/** 单渠道测试结果 */
export interface NotifyTestResult {
    channel: string
    ok: boolean
    message: string
}

/** 查询当前用户的通知配置（敏感字段脱敏） */
export function queryNotifyConfig() {
    return post<NotifyConfig>('/user/notify/query', {})
}

/** 保存通知配置（****** 表示沿用旧值） */
export function saveNotifyConfig(config: NotifyConfig) {
    return post<NotifyConfig>('/user/notify/save', config)
}

/** 向所有已启用渠道发送测试消息 */
export function testNotify() {
    return post<NotifyTestResult[]>('/user/notify/test', {})
}
