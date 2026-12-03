<script setup lang="ts">
/**
 * 版本更新检查（MR-18）
 *
 * 管理员手动触发；后端请求 GitHub Releases 并缓存 24 小时。
 * 只提示新版本与 Release 链接，不自动升级。
 */
import { onMounted, ref } from 'vue'
import { Snackbar } from '@varlet/ui'
import PageHeader from '@/components/PageHeader.vue'
import {
  checkUpdate,
  getUpdateStatus,
  setUpdateEnabled,
  type UpdateStatus,
} from '@/api/modules/update'

const status = ref<UpdateStatus | null>(null)
const loading = ref(false)
const saving = ref(false)
const error = ref('')

const loadStatus = async () => {
  loading.value = true
  error.value = ''
  try {
    status.value = await getUpdateStatus()
    // 首次进入且从未检查过时自动触发一次，避免页面空着
    if (status.value.enabled && !status.value.checkedAt && !status.value.error) {
      await runCheck(false)
    }
  } catch {
    error.value = '读取更新状态失败'
  } finally {
    loading.value = false
  }
}

const runCheck = async (force = true) => {
  loading.value = true
  error.value = ''
  try {
    status.value = await checkUpdate(force)
    if (status.value?.error) {
      error.value = status.value.error
    } else if (status.value?.updateAvailable) {
      Snackbar.success(`发现新版本 ${status.value.latestVersion}`)
    } else {
      Snackbar.success('当前已是最新版本')
    }
  } catch {
    error.value = '检查更新失败，请稍后重试'
  } finally {
    loading.value = false
  }
}

const toggleEnabled = async (value: boolean | string | number) => {
  const enabled = Boolean(value)
  saving.value = true
  try {
    status.value = await setUpdateEnabled(enabled)
    Snackbar.success(enabled ? '已开启更新检查' : '已关闭更新检查')
  } catch {
    Snackbar.error('保存失败')
  } finally {
    saving.value = false
  }
}

const openRelease = () => {
  const url = status.value?.releaseUrl
  if (url) window.open(url, '_blank')
}

onMounted(loadStatus)
</script>

<template>
  <div class="update-page">
    <PageHeader title="版本更新" show-back back-path="/admin" />

    <div class="page-body">
      <div class="card version-card">
        <div class="version-row">
          <span class="version-label">当前版本</span>
          <strong class="version-value">v{{ status?.currentVersion || '-' }}</strong>
        </div>
        <div class="version-row">
          <span class="version-label">最新版本</span>
          <strong class="version-value">{{ status?.latestVersion || '未检查' }}</strong>
        </div>
        <div class="version-row">
          <span class="version-label">上次检查</span>
          <span class="version-muted">{{ status?.checkedAt || '从未检查' }}</span>
        </div>

        <div v-if="status?.updateAvailable" class="banner banner-new">
          <span>发现新版本 {{ status.latestVersion }}</span>
          <button class="text-btn" @click="openRelease">查看 Release</button>
        </div>
        <div v-else-if="status && !status.enabled" class="banner banner-muted">
          更新检查已关闭
        </div>
        <div v-else-if="status?.checkedAt" class="banner banner-ok">
          当前已是最新版本
        </div>

        <div v-if="error" class="error-text">{{ error }}</div>

        <div class="actions">
          <button class="primary-btn" :disabled="loading || saving || !status?.enabled" @click="runCheck(true)">
            {{ loading ? '检查中…' : '立即检查' }}
          </button>
        </div>
      </div>

      <div class="card">
        <div class="setting-row">
          <div>
            <div class="setting-title">允许检查更新</div>
            <div class="setting-desc">关闭后不再请求 GitHub；不影响应用启动与使用</div>
          </div>
          <var-switch :model-value="status?.enabled ?? true" :disabled="saving" @change="toggleEnabled" />
        </div>
      </div>

      <div class="tip-card">
        <p>检查结果缓存 24 小时，请求超时 3 秒，失败不会影响启动。</p>
        <p>只提示新版本与 Release 链接，不会自动升级。</p>
        <p>GitHub 仓库：BaseOrange/Mrecord</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.update-page {
  min-height: 100vh;
  background: var(--bg-canvas);
  padding-bottom: calc(24px + env(safe-area-inset-bottom, 0px));
}

.page-body {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.card {
  background: var(--bg-surface);
  border-radius: 14px;
  padding: 18px 16px;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.04);
}

.version-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.version-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.version-label {
  color: var(--text-tertiary);
  font-size: 13px;
}

.version-value {
  color: var(--text-primary);
  font-size: 16px;
}

.version-muted {
  color: var(--text-tertiary);
  font-size: 13px;
}

.banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 10px;
  font-size: 13px;
}

.banner-new {
  background: var(--brand-soft);
  color: var(--brand);
}

.banner-ok {
  background: rgba(34, 197, 94, 0.1);
  color: #16a34a;
}

.banner-muted {
  background: var(--bg-surface-2);
  color: var(--text-tertiary);
}

.text-btn {
  border: none;
  background: transparent;
  color: inherit;
  font-weight: 600;
  cursor: pointer;
}

.error-text {
  color: #dc2626;
  font-size: 12px;
}

.actions {
  display: flex;
  justify-content: flex-end;
}

.primary-btn {
  border: none;
  border-radius: 10px;
  padding: 10px 18px;
  background: var(--brand);
  color: #fff;
  font-size: 14px;
  cursor: pointer;
}

.primary-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.setting-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-primary);
}

.setting-desc {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-tertiary);
  line-height: 1.4;
}

.tip-card {
  padding: 4px 4px 0;
  font-size: 12px;
  color: var(--text-tertiary);
  line-height: 1.7;
}

.tip-card p {
  margin: 0;
}
</style>
