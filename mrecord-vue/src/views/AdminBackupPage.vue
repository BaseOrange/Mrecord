<script setup lang="ts">
import {computed, onMounted, ref} from 'vue'
import {Snackbar} from '@varlet/ui'
import {
  downloadBackup,
  listBackups,
  restoreBackup,
  type BackupFile,
  type BackupListResponse,
} from '@/api'
import PageHeader from '@/components/PageHeader.vue'

const loading = ref(true)
const downloading = ref(false)
const downloadingFile = ref('')
const restoring = ref(false)
const data = ref<BackupListResponse | null>(null)
const selectedFile = ref<File | null>(null)
const confirmVisible = ref(false)
const notice = ref('')
const fileInput = ref<HTMLInputElement | null>(null)

const files = computed<BackupFile[]>(() => data.value?.files ?? [])

onMounted(load)

async function load() {
  loading.value = true
  try {
    data.value = await listBackups()
  } catch {
    // 拦截器已提示
  } finally {
    loading.value = false
  }
}

/** 把 Blob 转成本地下载文件 */
function saveBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  document.body.appendChild(link)
  link.click()
  link.remove()
  URL.revokeObjectURL(url)
}

/**
 * 下载接口在业务失败时返回 JSON（HTTP 200），成功时才是 SQLite 二进制。
 * 通过 MIME 区分，避免把错误 JSON 当成 .db 文件保存。
 */
async function saveDownloadedBlob(blob: Blob, filename: string) {
  if (blob.type.includes('application/json')) {
    const text = await blob.text()
    let message = '下载失败'
    try {
      message = JSON.parse(text)?.message || message
    } catch {
      // 保留默认文案
    }
    throw new Error(message)
  }
  saveBlob(blob, filename)
}

function timestampName() {
  const now = new Date()
  const pad = (value: number) => String(value).padStart(2, '0')
  return `mrecord-${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}.db`
}

async function handleDownloadCurrent() {
  if (downloading.value) return
  downloading.value = true
  try {
    const blob = await downloadBackup()
    await saveDownloadedBlob(blob, timestampName())
    Snackbar.success('当前数据库已下载')
  } catch (error) {
    Snackbar.error(error instanceof Error ? error.message : '下载失败')
  } finally {
    downloading.value = false
  }
}

async function handleDownloadFile(file: BackupFile) {
  if (downloadingFile.value) return
  downloadingFile.value = file.filename
  try {
    const blob = await downloadBackup(file.filename)
    await saveDownloadedBlob(blob, file.filename)
  } catch (error) {
    Snackbar.error(error instanceof Error ? error.message : '下载失败')
  } finally {
    downloadingFile.value = ''
  }
}

function pickFile() {
  fileInput.value?.click()
}

function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  if (!file.name.toLowerCase().endsWith('.db')) {
    Snackbar.warning('请选择 .db 备份文件')
    return
  }
  if (file.size > 512 * 1024 * 1024) {
    Snackbar.warning('备份文件不能超过 512MB')
    return
  }
  selectedFile.value = file
  confirmVisible.value = true
  notice.value = ''
}

function cancelRestore() {
  selectedFile.value = null
  confirmVisible.value = false
}

async function confirmRestore() {
  const file = selectedFile.value
  if (!file || restoring.value) return
  restoring.value = true
  try {
    const result = await restoreBackup(file)
    notice.value = result.message || '备份校验通过，重启应用后生效'
    Snackbar.success('备份已校验，重启后生效')
    selectedFile.value = null
    confirmVisible.value = false
    await load()
  } catch {
    // 拦截器已提示（原因来自后端校验）
  } finally {
    restoring.value = false
  }
}

function formatSize(bytes: number) {
  if (!bytes) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

function kindLabel(kind: string) {
  return kind === 'pre-restore' ? '恢复前快照' : '自动备份'
}
</script>

<template>
  <div class="admin-backup-page">
    <PageHeader title="数据备份" show-back back-path="/admin" />

    <div class="page-body">
      <div v-if="loading" class="loading-wrapper">
        <var-loading type="circle" color="var(--brand)" />
      </div>

      <template v-else>
        <div class="info-card">
          <div class="info-title">当前数据库</div>
          <div class="info-row">
            <span class="info-label">文件路径</span>
            <span class="info-value mono">{{ data?.databasePath || '-' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">文件大小</span>
            <span class="info-value">{{ formatSize(data?.databaseSize || 0) }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">schema 版本</span>
            <span class="info-value">v{{ data?.schemaVersion ?? '-' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">备份目录</span>
            <span class="info-value mono">{{ data?.backupDir || '-' }}</span>
          </div>
          <div class="info-hint">
            每日自动备份一次，保留最近 {{ data?.retention ?? 7 }} 份。备份文件包含全站用户数据与系统密钥，仅管理员可见。
          </div>
        </div>

        <div class="action-card">
          <button class="action-btn action-btn--primary" :disabled="downloading" @click="handleDownloadCurrent">
            {{ downloading ? '生成中...' : '下载当前数据库' }}
          </button>
          <button class="action-btn" :disabled="restoring" @click="pickFile">上传备份并恢复</button>
          <button class="action-btn" @click="load">刷新列表</button>
          <input ref="fileInput" type="file" accept=".db,application/octet-stream" hidden @change="onFileChange" />
        </div>

        <div v-if="notice" class="notice-card">{{ notice }}</div>

        <div v-if="confirmVisible && selectedFile" class="danger-card">
          <div class="danger-title">确认恢复这个备份？</div>
          <div class="danger-file mono">{{ selectedFile.name }}（{{ formatSize(selectedFile.size) }}）</div>
          <div class="danger-text">
            恢复会覆盖当前数据库中的所有用户、账簿和配置。系统会在恢复前自动备份当前库；确认后需重启应用才会生效。
          </div>
          <div class="danger-actions">
            <button class="action-btn" :disabled="restoring" @click="cancelRestore">取消</button>
            <button class="action-btn action-btn--danger" :disabled="restoring" @click="confirmRestore">
              {{ restoring ? '校验中...' : '确认恢复' }}
            </button>
          </div>
        </div>

        <div class="list-card">
          <div class="list-title">备份文件</div>
          <div v-if="files.length === 0" class="empty">暂无备份，下载当前数据库即可生成第一份。</div>
          <div v-for="file in files" :key="file.filename" class="file-row">
            <div class="file-main">
              <div class="file-name mono">{{ file.filename }}</div>
              <div class="file-meta">
                {{ formatSize(file.size) }} · {{ file.modifiedAt || '时间未知' }} ·
                <span :class="['file-kind', file.kind === 'pre-restore' ? 'file-kind--warn' : '']">
                  {{ kindLabel(file.kind) }}
                </span>
              </div>
            </div>
            <button
              class="file-download"
              :disabled="!!downloadingFile"
              @click="handleDownloadFile(file)"
            >
              {{ downloadingFile === file.filename ? '下载中' : '下载' }}
            </button>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.admin-backup-page {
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

.loading-wrapper {
  display: flex;
  justify-content: center;
  padding: 60px 0;
}

.info-card,
.action-card,
.list-card,
.notice-card,
.danger-card {
  background: var(--bg-surface);
  border-radius: 14px;
  padding: 16px;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.04);
}

.info-title,
.list-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 12px;
}

.info-row {
  display: flex;
  gap: 12px;
  padding: 5px 0;
  font-size: 13px;
}

.info-label {
  color: var(--text-tertiary);
  flex-shrink: 0;
  width: 72px;
}

.info-value {
  color: var(--text-primary);
  word-break: break-all;
  flex: 1;
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
}

.info-hint {
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--separator);
  font-size: 12px;
  line-height: 1.6;
  color: var(--text-tertiary);
}

.action-card {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.action-btn {
  border: 1px solid var(--separator);
  background: var(--bg-surface);
  color: var(--text-primary);
  border-radius: 10px;
  padding: 10px 14px;
  font-size: 14px;
  cursor: pointer;
}

.action-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.action-btn--primary {
  background: var(--brand);
  border-color: var(--brand);
  color: #fff;
}

.action-btn--danger {
  background: #e5484d;
  border-color: #e5484d;
  color: #fff;
}

.notice-card {
  font-size: 13px;
  line-height: 1.6;
  color: var(--brand);
  background: var(--brand-soft);
}

.danger-card {
  border: 1px solid rgba(229, 72, 77, 0.4);
}

.danger-title {
  font-size: 15px;
  font-weight: 600;
  color: #e5484d;
  margin-bottom: 8px;
}

.danger-file {
  color: var(--text-secondary);
  margin-bottom: 8px;
  word-break: break-all;
}

.danger-text {
  font-size: 13px;
  line-height: 1.6;
  color: var(--text-secondary);
}

.danger-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 14px;
}

.empty {
  font-size: 13px;
  color: var(--text-tertiary);
  padding: 8px 0;
}

.file-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 0;
  border-top: 1px solid var(--separator);
}

.file-row:first-of-type {
  border-top: none;
}

.file-main {
  flex: 1;
  min-width: 0;
}

.file-name {
  color: var(--text-primary);
  word-break: break-all;
}

.file-meta {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-tertiary);
}

.file-kind {
  color: var(--text-secondary);
}

.file-kind--warn {
  color: #d97706;
}

.file-download {
  flex-shrink: 0;
  border: none;
  background: var(--brand-soft);
  color: var(--brand);
  border-radius: 8px;
  padding: 7px 12px;
  font-size: 13px;
  cursor: pointer;
}

.file-download:disabled {
  opacity: 0.6;
}
</style>
