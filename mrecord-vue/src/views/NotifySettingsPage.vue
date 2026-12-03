<script setup lang="ts">
/**
 * 通知设置（MR-04）
 *
 * 用户自助配置 Bark / ntfy / 企业微信 / 飞书 / Telegram / 通用 Webhook。
 * 邮件仍是默认渠道，这里的渠道在月度提醒、年度总结、导出完成时额外推送。
 * 敏感字段由后端返回 ******，保存时原样回传表示沿用旧值；清空输入框即清除。
 */
import { onMounted, reactive, ref } from 'vue'
import { Snackbar } from '@varlet/ui'
import PageHeader from '@/components/PageHeader.vue'
import {
  queryNotifyConfig,
  saveNotifyConfig,
  testNotify,
} from '@/api/modules/notify'
import type { NotifyConfig, NotifyTestResult } from '@/api/modules/notify'

const MASK = '******'

const config = reactive<NotifyConfig>({
  bark: { enabled: false, deviceKey: '', serverUrl: '' },
  ntfy: { enabled: false, serverUrl: '', topic: '', token: '' },
  wecom: { enabled: false, webhookUrl: '' },
  feishu: { enabled: false, webhookUrl: '', secret: '' },
  telegram: { enabled: false, botToken: '', chatId: '' },
  webhook: { enabled: false, url: '', secret: '' },
})

const loading = ref(false)
const saving = ref(false)
const testing = ref(false)
const testResults = ref<NotifyTestResult[]>([])
const showTestResults = ref(false)

const secretPlaceholder = (value?: string) =>
  value === MASK ? '已配置，保持 ****** 不修改；清空则删除' : ''

// 后端 Option 字段为空时返回 null，统一转成空串，避免 var-input 绑定 null。
const optional = (value?: string | null) => value ?? ''

const applyConfig = (next: NotifyConfig) => {
  Object.assign(config.bark, next.bark, { serverUrl: optional(next.bark.serverUrl) })
  Object.assign(config.ntfy, next.ntfy, {
    serverUrl: optional(next.ntfy.serverUrl),
    token: optional(next.ntfy.token),
  })
  Object.assign(config.wecom, next.wecom)
  Object.assign(config.feishu, next.feishu, { secret: optional(next.feishu.secret) })
  Object.assign(config.telegram, next.telegram)
  Object.assign(config.webhook, next.webhook, { secret: optional(next.webhook.secret) })
}

const fetchConfig = async () => {
  loading.value = true
  try {
    applyConfig(await queryNotifyConfig())
  } catch (error) {
    // 请求拦截器已统一弹出后端错误文案，这里只记录，避免重复提示
    console.error('[NOTIFY] 加载通知配置失败', error)
  } finally {
    loading.value = false
  }
}

const save = async () => {
  saving.value = true
  try {
    applyConfig(await saveNotifyConfig(config))
    Snackbar.success('通知配置已保存')
  } catch (error) {
    // 请求拦截器已统一弹出后端错误文案，这里只记录，避免重复提示
    console.error('[NOTIFY] 保存通知配置失败', error)
  } finally {
    saving.value = false
  }
}

const test = async () => {
  testing.value = true
  try {
    testResults.value = await testNotify()
    if (testResults.value.length === 0) {
      Snackbar.warning('请先启用并保存至少一个通知渠道')
      return
    }
    showTestResults.value = true
  } catch (error) {
    // 请求拦截器已统一弹出后端错误文案，这里只记录，避免重复提示
    console.error('[NOTIFY] 测试通知失败', error)
  } finally {
    testing.value = false
  }
}

onMounted(fetchConfig)
</script>

<template>
  <PageHeader title="通知设置" show-back />

  <div class="page-body">
    <div class="intro-card">
      <div class="intro-title">邮件之外的提醒渠道</div>
      <div class="intro-desc">
        月度记账提醒、年度总结、导出完成时，除邮件外还会推送到这里已启用的渠道。
        不启用任何渠道时，行为与之前完全一致。
      </div>
    </div>

    <!-- Bark -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">Bark</div>
          <div class="section-desc">iPhone 推送，默认 api.day.app</div>
        </div>
        <var-switch v-model="config.bark.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.bark.deviceKey"
        clearable
        placeholder="Bark 设备 key"
        :disabled="!config.bark.enabled"
      />
      <var-input
        v-model="config.bark.serverUrl"
        clearable
        placeholder="服务地址（可选，默认 https://api.day.app）"
        :disabled="!config.bark.enabled"
      />
    </section>

    <!-- ntfy -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">ntfy</div>
          <div class="section-desc">自托管或公共 ntfy 主题</div>
        </div>
        <var-switch v-model="config.ntfy.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.ntfy.serverUrl"
        clearable
        placeholder="服务地址（可选，默认 https://ntfy.sh）"
        :disabled="!config.ntfy.enabled"
      />
      <var-input
        v-model="config.ntfy.topic"
        clearable
        placeholder="主题名，例如 mrecord-reminder"
        :disabled="!config.ntfy.enabled"
      />
      <var-input
        v-model="config.ntfy.token"
        clearable
        :placeholder="secretPlaceholder(config.ntfy.token) || '访问令牌（可选）'"
        :disabled="!config.ntfy.enabled"
      />
    </section>

    <!-- 企业微信 -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">企业微信</div>
          <div class="section-desc">群机器人 Webhook</div>
        </div>
        <var-switch v-model="config.wecom.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.wecom.webhookUrl"
        clearable
        :placeholder="secretPlaceholder(config.wecom.webhookUrl) || '群机器人 Webhook 地址'"
        :disabled="!config.wecom.enabled"
      />
    </section>

    <!-- 飞书 -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">飞书</div>
          <div class="section-desc">群机器人 Webhook，可选签名校验</div>
        </div>
        <var-switch v-model="config.feishu.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.feishu.webhookUrl"
        clearable
        :placeholder="secretPlaceholder(config.feishu.webhookUrl) || '群机器人 Webhook 地址'"
        :disabled="!config.feishu.enabled"
      />
      <var-input
        v-model="config.feishu.secret"
        clearable
        :placeholder="secretPlaceholder(config.feishu.secret) || '签名密钥（可选）'"
        :disabled="!config.feishu.enabled"
      />
    </section>

    <!-- Telegram -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">Telegram</div>
          <div class="section-desc">通过 Bot 发送消息</div>
        </div>
        <var-switch v-model="config.telegram.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.telegram.botToken"
        clearable
        :placeholder="secretPlaceholder(config.telegram.botToken) || 'Bot Token，例如 123456:ABC-DEF'"
        :disabled="!config.telegram.enabled"
      />
      <var-input
        v-model="config.telegram.chatId"
        clearable
        placeholder="Chat ID，例如 10001 或 @channel"
        :disabled="!config.telegram.enabled"
      />
    </section>

    <!-- 通用 Webhook -->
    <section class="section-card">
      <div class="section-head">
        <div>
          <div class="section-title">通用 Webhook</div>
          <div class="section-desc">POST JSON，可选 HMAC-SHA256 签名</div>
        </div>
        <var-switch v-model="config.webhook.enabled" :disabled="saving" />
      </div>
      <var-input
        v-model="config.webhook.url"
        clearable
        :placeholder="secretPlaceholder(config.webhook.url) || '接收地址，例如 https://example.com/hook'"
        :disabled="!config.webhook.enabled"
      />
      <var-input
        v-model="config.webhook.secret"
        clearable
        :placeholder="secretPlaceholder(config.webhook.secret) || '签名密钥（可选，写入 X-Mrecord-Signature）'"
        :disabled="!config.webhook.enabled"
      />
    </section>

    <div class="actions">
      <var-button type="primary" block :loading="saving" :disabled="loading" @click="save">
        保存配置
      </var-button>
      <var-button block :loading="testing" :disabled="loading" @click="test">
        发送测试通知
      </var-button>
    </div>

    <div class="footnote">
      测试通知只会发送到已启用的渠道；密钥仅保存在本机数据库中，接口返回时会脱敏。
    </div>
  </div>

  <var-dialog v-model:show="showTestResults" title="测试结果">
    <div class="test-list">
      <div v-for="result in testResults" :key="result.channel" class="test-row">
        <div class="test-head">
          <span class="test-channel">{{ result.channel }}</span>
          <span :class="['test-status', result.ok ? 'test-status--ok' : 'test-status--fail']">
            {{ result.ok ? '成功' : '失败' }}
          </span>
        </div>
        <div class="test-message">{{ result.message }}</div>
      </div>
    </div>
  </var-dialog>
</template>

<style scoped>
.page-body {
  padding: 12px 16px 32px;
}

.intro-card {
  background: var(--brand-soft, #fff4ec);
  border: 1px solid rgba(255, 101, 0, 0.15);
  border-radius: 14px;
  padding: 14px;
  margin-bottom: 12px;
}

.intro-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--brand, #ff6500);
  margin-bottom: 6px;
}

.intro-desc {
  font-size: 13px;
  line-height: 1.6;
  color: #7a5230;
}

.section-card {
  background: var(--surface, #fff);
  border-radius: 14px;
  padding: 14px;
  margin-bottom: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.section-title {
  font-size: 15px;
  font-weight: 600;
}

.section-desc {
  margin-top: 3px;
  font-size: 12px;
  color: #999;
}

.actions {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-top: 18px;
}

.footnote {
  margin-top: 14px;
  font-size: 12px;
  line-height: 1.6;
  color: #999;
  text-align: center;
}

.test-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.test-row {
  border-bottom: 1px solid #f0f0f0;
  padding-bottom: 8px;
}

.test-row:last-child {
  border-bottom: none;
}

.test-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 3px;
}

.test-channel {
  font-weight: 600;
}

.test-status {
  font-size: 12px;
}

.test-status--ok {
  color: #18a058;
}

.test-status--fail {
  color: #d03050;
}

.test-message {
  font-size: 12px;
  color: #777;
  line-height: 1.5;
  word-break: break-all;
}
</style>
