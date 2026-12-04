<script setup lang="ts">
/**
 * 历史数据导入（MR-08）
 *
 * 三步：选择账簿与 CSV → 预览并映射账户 → 单事务导入。
 * CSV 解析在本地完成，账户到模板项的映射由用户确认；后端负责权限、冲突策略、
 * 事务写入与汇总重算。
 */
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { Snackbar } from '@varlet/ui'
import PageHeader from '@/components/PageHeader.vue'
import { listBooks } from '@/api/modules/book'
import type { BookInfo } from '@/api/modules/book'
import { listTempItems } from '@/api/modules/tempItem'
import type { FinTemplateItem } from '@/api/modules/tempItem'
import { importHistory } from '@/api/modules/importHistory'
import type { ImportHistoryMapping, ImportHistoryResult } from '@/api/modules/importHistory'
import { buildImportTemplate, parseImportCsv } from '@/utils/csvImport'
import type { ParsedImportCsv } from '@/utils/csvImport'

const router = useRouter()

// ==================== 账簿 ====================
const books = ref<BookInfo[]>([])
const loadingBooks = ref(false)
const bookId = ref('')
const templateItems = ref<FinTemplateItem[]>([])
const loadingItems = ref(false)

const fetchBooks = async () => {
  loadingBooks.value = true
  try {
    const res = await listBooks({ pageNum: 1, pageSize: 100 })
    books.value = (res.records || []).filter((b) => b.role !== 'viewer')
    if (!bookId.value && books.value.length > 0) {
      bookId.value = books.value[0].id || ''
      await loadTemplateItems()
    }
  } catch {
    // 拦截器已处理
  } finally {
    loadingBooks.value = false
  }
}

const loadTemplateItems = async () => {
  templateItems.value = []
  if (!bookId.value) return
  loadingItems.value = true
  try {
    templateItems.value = await listTempItems({ bookId: bookId.value })
  } catch {
    templateItems.value = []
  } finally {
    loadingItems.value = false
  }
}

// ==================== CSV 解析 ====================
const fileInput = ref<HTMLInputElement | null>(null)
const fileName = ref('')
const parsed = ref<ParsedImportCsv | null>(null)
const parsing = ref(false)

interface MappingRow {
  sourceName: string
  /** 已有模板项 ID，或 __new__ 表示新建 */
  selected: string
  newItemName: string
  newItemType: number
}

const mappings = ref<MappingRow[]>([])

const typeLabel = (type?: number) => {
  if (type === 1) return '资产'
  if (type === -1) return '负债'
  return '仅记录'
}

const initMappings = () => {
  if (!parsed.value) {
    mappings.value = []
    return
  }
  const byName = new Map<string, FinTemplateItem>()
  for (const item of templateItems.value) {
    const key = (item.itemName || '').trim().toLowerCase()
    if (key && !byName.has(key)) byName.set(key, item)
  }
  mappings.value = parsed.value.itemNames.map((name) => {
    const matched = byName.get(name.trim().toLowerCase())
    return {
      sourceName: name,
      selected: matched?.id || '__new__',
      newItemName: name,
      newItemType: 1,
    }
  })
}

const onBookChange = async () => {
  parsed.value = null
  result.value = null
  fileName.value = ''
  mappings.value = []
  await loadTemplateItems()
}

const handleFileChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  if (!file.name.toLowerCase().endsWith('.csv')) {
    Snackbar.warning('请选择 .csv 文件')
    return
  }
  if (file.size > 5 * 1024 * 1024) {
    Snackbar.warning('CSV 文件不能超过 5MB')
    return
  }
  parsing.value = true
  try {
    const text = await file.text()
    parsed.value = parseImportCsv(text)
    fileName.value = file.name
    result.value = null
    initMappings()
    if (parsed.value.issues.length > 0) {
      Snackbar.warning(`有 ${parsed.value.issues.length} 处格式问题，请按行号修正后重新选择`)
    }
  } catch {
    Snackbar.error('读取 CSV 失败，请确认文件编码为 UTF-8')
  } finally {
    parsing.value = false
  }
}

const downloadTemplate = () => {
  if (!bookId.value) {
    Snackbar.warning('请先选择账簿')
    return
  }
  if (loadingItems.value) {
    Snackbar.warning('账目模板加载中，请稍候')
    return
  }
  const activeNames = templateItems.value
    .filter((item) => item.archived !== 1)
    .map((item) => (item.itemName || '').trim())
    .filter(Boolean)
  if (activeNames.length === 0) {
    Snackbar.warning('当前账簿还没有记账项，请先到「账目模板」中添加')
    return
  }
  const sample = buildImportTemplate(templateItems.value)
  const blob = new Blob([`\uFEFF${sample}`], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = 'mrecord-history-import-template.csv'
  link.click()
  URL.revokeObjectURL(url)
  Snackbar.success(`已按当前账簿的 ${activeNames.length} 个记账项生成模板`)
}

// ==================== 预览 / 映射状态 ====================
const monthRange = computed(() => {
  const months = parsed.value?.months || []
  if (months.length === 0) return '-'
  return months.length === 1 ? months[0] : `${months[0]} ~ ${months[months.length - 1]}`
})

const mappedCount = computed(
  () =>
    mappings.value.filter(
      (m) => m.selected && (m.selected !== '__new__' || m.newItemName.trim() !== ''),
    ).length,
)

const hasMappingGap = computed(
  () => mappings.value.length > 0 && mappedCount.value < mappings.value.length,
)

const canImport = computed(
  () =>
    !!bookId.value &&
    !!parsed.value &&
    parsed.value.rows.length > 0 &&
    parsed.value.issues.length === 0 &&
    !hasMappingGap.value &&
    !importing.value,
)

// ==================== 导入 ====================
const policy = ref<'skip' | 'overwrite'>('skip')
const importing = ref(false)
const result = ref<ImportHistoryResult | null>(null)

const buildMappings = (): ImportHistoryMapping[] =>
  mappings.value.map((m) => {
    if (m.selected === '__new__') {
      return {
        sourceName: m.sourceName,
        newItemName: m.newItemName.trim(),
        newItemType: m.newItemType,
      }
    }
    return { sourceName: m.sourceName, templateItemId: m.selected }
  })

const handleImport = async () => {
  if (!parsed.value || !canImport.value) return
  importing.value = true
  try {
    result.value = await importHistory({
      bookId: bookId.value,
      policy: policy.value,
      rows: parsed.value.rows.map((row) => ({
        line: row.line,
        year: row.year,
        month: row.month,
        sourceName: row.sourceName,
        value: row.value,
        note: row.note || undefined,
      })),
      mappings: buildMappings(),
    })
    await loadTemplateItems()
    Snackbar.success(`已导入 ${result.value.importedMonths} 个月份`)
    window.scrollTo({ top: 0, behavior: 'smooth' })
  } catch {
    // 拦截器已处理，保留当前预览便于修正
  } finally {
    importing.value = false
  }
}

const resetForAnother = () => {
  parsed.value = null
  result.value = null
  fileName.value = ''
  mappings.value = []
  policy.value = 'skip'
  window.scrollTo({ top: 0, behavior: 'smooth' })
}

const goStats = () => {
  if (bookId.value) router.push(`/book/${bookId.value}/stats`)
}

onMounted(fetchBooks)
</script>

<template>
  <div class="import-page">
    <PageHeader title="历史数据导入" show-back />

    <div class="page-body">
      <div v-if="!loadingBooks && books.length === 0" class="empty-card">
        <div class="empty-icon">📚</div>
        <div class="empty-title">还没有账簿</div>
        <div class="empty-sub">先创建账簿并添加记账项，再导入历史数据</div>
        <button class="primary-btn" @click="router.push('/book')">去创建账簿</button>
      </div>

      <template v-else>
        <!-- 1. 选择账簿与文件 -->
        <div class="card">
          <div class="card-title">1. 选择账簿与 CSV</div>

          <div class="form-item">
            <label class="form-label">目标账簿</label>
            <select v-model="bookId" class="form-select" @change="onBookChange">
              <option v-for="book in books" :key="book.id" :value="book.id">
                {{ book.bookName }}
              </option>
            </select>
          </div>

          <div class="file-actions">
            <button class="ghost-btn" @click="downloadTemplate">下载模板</button>
            <button class="primary-btn" :disabled="parsing || !bookId" @click="fileInput?.click()">
              {{ parsing ? '解析中...' : '选择 CSV 文件' }}
            </button>
            <input
              ref="fileInput"
              type="file"
              accept=".csv,text/csv"
              class="file-input"
              @change="handleFileChange"
            />
          </div>

          <div v-if="fileName" class="file-name">
            已选择：{{ fileName }}
            <span v-if="parsed">（{{ parsed.rows.length }} 行有效数据）</span>
          </div>

          <p class="hint">
            长表格式，必需列：<code>year, month, item_name, value</code>，可选 <code>note</code>。
            同一月份可写多行账户，备注只需写在其中一行。
          </p>

          <p class="hint">
            「下载模板」按当前账簿未归档的记账项生成最近两个完整月份的数据行，金额留空待填；
            已归档项可在下方映射时手动选择。
          </p>
        </div>

        <!-- 2. 预览与映射 -->
        <div v-if="parsed" class="card">
          <div class="card-title">
            2. 预览与账户映射
            <span v-if="parsed.issues.length === 0" class="ok-badge">格式通过</span>
          </div>

          <div class="stat-grid">
            <div class="stat">
              <strong>{{ parsed.rows.length }}</strong>
              <span>数据行</span>
            </div>
            <div class="stat">
              <strong>{{ parsed.itemNames.length }}</strong>
              <span>账户</span>
            </div>
            <div class="stat">
              <strong>{{ parsed.months.length }}</strong>
              <span>月份</span>
            </div>
            <div class="stat">
              <strong class="stat-range">{{ monthRange }}</strong>
              <span>时间范围</span>
            </div>
          </div>

          <div v-if="parsed.missingMonths.length > 0" class="warning-box">
            时间范围内缺少 {{ parsed.missingMonths.length }} 个月份：
            {{ parsed.missingMonths.slice(0, 12).join('、') }}
            <span v-if="parsed.missingMonths.length > 12">…</span>
          </div>

          <div v-if="parsed.issues.length > 0" class="error-box">
            <div class="error-title">发现 {{ parsed.issues.length }} 处问题，修正 CSV 后重新选择</div>
            <ul class="issue-list">
              <li v-for="(issue, index) in parsed.issues.slice(0, 20)" :key="index">
                <span class="issue-line">第 {{ issue.line }} 行</span>
                {{ issue.message }}
              </li>
            </ul>
            <div v-if="parsed.issues.length > 20" class="more-issues">
              仅显示前 20 条
            </div>
          </div>

          <template v-else-if="parsed.rows.length > 0">
            <div class="mapping-head">
              <span>账户映射</span>
              <span class="mapping-count">已映射 {{ mappedCount }} / {{ mappings.length }}</span>
            </div>

            <div class="mapping-list">
              <div v-for="m in mappings" :key="m.sourceName" class="mapping-row">
                <div class="mapping-source" :title="m.sourceName">{{ m.sourceName }}</div>
                <select v-model="m.selected" class="form-select mapping-select">
                  <option value="">请选择模板项</option>
                  <option value="__new__">➕ 新建模板项</option>
                  <option v-for="item in templateItems" :key="item.id" :value="item.id">
                    {{ item.itemName }}（{{ typeLabel(item.itemType) }}{{ item.archived === 1 ? '，已归档' : '' }}）
                  </option>
                </select>
                <div v-if="m.selected === '__new__'" class="new-item-row">
                  <input
                    v-model="m.newItemName"
                    class="form-input new-name"
                    placeholder="模板项名称"
                  />
                  <select v-model.number="m.newItemType" class="form-select new-type">
                    <option :value="1">资产</option>
                    <option :value="-1">负债</option>
                    <option :value="0">仅记录</option>
                  </select>
                </div>
              </div>
            </div>

            <div class="policy-section">
              <div class="form-label">已有月份的处理方式</div>
              <label class="policy-option" :class="{ active: policy === 'skip' }">
                <input v-model="policy" type="radio" value="skip" />
                <span>
                  <strong>跳过已有月份</strong>
                  <small>保留现有数据，只导入空月份（推荐）</small>
                </span>
              </label>
              <label class="policy-option" :class="{ active: policy === 'overwrite' }">
                <input v-model="policy" type="radio" value="overwrite" />
                <span>
                  <strong>覆盖已有月份</strong>
                  <small>用 CSV 数据替换该月全部记账项，操作不可撤销</small>
                </span>
              </label>
            </div>

            <button class="primary-btn import-btn" :disabled="!canImport" @click="handleImport">
              {{ importing ? '导入中...' : `导入 ${parsed.months.length} 个月 / ${parsed.rows.length} 行` }}
            </button>
          </template>
        </div>

        <!-- 3. 结果 -->
        <div v-if="result" class="card result-card">
          <div class="card-title">3. 导入结果</div>
          <div class="result-grid">
            <div class="result-stat">
              <strong>{{ result.importedMonths }}</strong>
              <span>个月已导入</span>
            </div>
            <div class="result-stat">
              <strong>{{ result.rowCount }}</strong>
              <span>行明细</span>
            </div>
            <div class="result-stat">
              <strong>{{ result.createdItems }}</strong>
              <span>个新模板项</span>
            </div>
          </div>

          <div v-if="result.skippedMonths.length > 0" class="warning-box">
            以下月份已有数据，按「跳过」策略未导入：{{ result.skippedMonths.join('、') }}
          </div>

          <div class="month-result-list">
            <span
              v-for="m in result.months"
              :key="`${m.year}-${m.month}`"
              class="month-chip"
              :class="m.status === 'imported' ? 'chip-ok' : 'chip-skip'"
            >
              {{ m.year }}-{{ String(m.month).padStart(2, '0') }}
              {{ m.status === 'imported' ? `+${m.rowCount}` : '跳过' }}
            </span>
          </div>

          <div class="result-actions">
            <button class="ghost-btn" @click="resetForAnother">继续导入</button>
            <button class="primary-btn" @click="goStats">查看统计</button>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.import-page {
  min-height: 100vh;
  background: var(--bg-canvas);
  padding-bottom: calc(24px + env(safe-area-inset-bottom, 0px));
}

.page-body {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.card {
  background: var(--bg-surface);
  border-radius: 16px;
  padding: 20px 16px;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.04);
}

.card-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.ok-badge {
  font-size: 11px;
  font-weight: 500;
  color: var(--semantic-down, #34a853);
  background: rgba(52, 168, 83, 0.1);
  border-radius: 6px;
  padding: 2px 8px;
}

.form-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 14px;
}

.form-label {
  font-size: 13px;
  color: var(--text-secondary);
  font-weight: 500;
}

.form-select,
.form-input {
  height: 44px;
  padding: 0 12px;
  border: 1px solid var(--separator);
  border-radius: 10px;
  font-size: 15px;
  color: var(--text-primary);
  background: var(--bg-surface-2);
  outline: none;
  -webkit-appearance: none;
  appearance: none;
}

.form-select {
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%23999' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='6 9 12 15 18 9'%3E%3C/polyline%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 12px center;
  padding-right: 32px;
}

.form-select:focus,
.form-input:focus {
  border-color: var(--brand);
  background: var(--bg-surface);
}

.file-actions {
  display: flex;
  gap: 10px;
}

.file-input {
  display: none;
}

.file-name {
  margin-top: 10px;
  font-size: 13px;
  color: var(--text-secondary);
}

.hint {
  margin: 12px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--text-tertiary);
}

.hint code {
  background: var(--bg-surface-2);
  border-radius: 4px;
  padding: 1px 4px;
  font-size: 11px;
}

.ghost-btn {
  height: 44px;
  padding: 0 16px;
  border: 1px solid var(--separator);
  border-radius: 10px;
  background: var(--bg-surface);
  color: var(--text-primary);
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}

.ghost-btn:active {
  background: var(--bg-surface-2);
}

.primary-btn {
  height: 44px;
  padding: 0 18px;
  border: none;
  border-radius: 10px;
  background: var(--brand);
  color: #fff;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  transition: opacity 0.2s, transform 0.2s;
}

.primary-btn:active:not(:disabled) {
  background: var(--brand-deep);
  transform: scale(0.98);
}

.primary-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.stat-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  margin-bottom: 14px;
}

.stat {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 10px 4px;
  background: var(--bg-surface-2);
  border-radius: 10px;
  text-align: center;
}

.stat strong {
  font-size: 18px;
  color: var(--text-primary);
}

.stat .stat-range {
  font-size: 12px;
  line-height: 1.4;
}

.stat span {
  font-size: 11px;
  color: var(--text-tertiary);
}

.warning-box {
  margin: 12px 0;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(255, 159, 10, 0.1);
  color: var(--orange, #b26a00);
  font-size: 12px;
  line-height: 1.6;
}

.error-box {
  margin: 12px 0;
  padding: 12px;
  border-radius: 10px;
  background: rgba(255, 59, 48, 0.08);
  color: var(--semantic-up, #d93025);
  font-size: 12px;
}

.error-title {
  font-weight: 600;
  margin-bottom: 8px;
}

.issue-list {
  margin: 0;
  padding-left: 18px;
  display: flex;
  flex-direction: column;
  gap: 5px;
  max-height: 240px;
  overflow-y: auto;
}

.issue-line {
  font-weight: 600;
  margin-right: 4px;
}

.more-issues {
  margin-top: 6px;
  color: var(--text-tertiary);
}

.mapping-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin: 16px 0 10px;
  font-size: 14px;
  font-weight: 600;
  color: var(--text-primary);
}

.mapping-count {
  font-size: 12px;
  font-weight: 400;
  color: var(--text-tertiary);
}

.mapping-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  max-height: 360px;
  overflow-y: auto;
}

.mapping-row {
  display: grid;
  grid-template-columns: minmax(90px, 1fr) minmax(140px, 1.4fr);
  gap: 8px;
  align-items: center;
}

.mapping-source {
  font-size: 13px;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mapping-select {
  height: 40px;
  font-size: 13px;
}

.new-item-row {
  grid-column: 1 / -1;
  display: grid;
  grid-template-columns: 1fr 96px;
  gap: 8px;
  padding: 8px;
  border-radius: 8px;
  background: var(--bg-surface-2);
}

.new-name,
.new-type {
  height: 38px;
  font-size: 13px;
}

.policy-section {
  margin-top: 18px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.policy-option {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 10px 12px;
  border: 1px solid var(--separator);
  border-radius: 10px;
  cursor: pointer;
}

.policy-option.active {
  border-color: var(--brand);
  background: color-mix(in srgb, var(--brand) 6%, transparent);
}

.policy-option input {
  margin-top: 2px;
  accent-color: var(--brand);
}

.policy-option span {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.policy-option strong {
  font-size: 13px;
  color: var(--text-primary);
}

.policy-option small {
  font-size: 11px;
  color: var(--text-tertiary);
  line-height: 1.5;
}

.import-btn {
  width: 100%;
  margin-top: 16px;
  height: 46px;
  font-size: 15px;
}

.result-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.result-stat {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 12px 6px;
  background: var(--bg-surface-2);
  border-radius: 10px;
}

.result-stat strong {
  font-size: 22px;
  color: var(--brand);
}

.result-stat span {
  font-size: 11px;
  color: var(--text-tertiary);
}

.month-result-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: 14px 0;
}

.month-chip {
  font-size: 11px;
  padding: 4px 8px;
  border-radius: 6px;
}

.chip-ok {
  color: var(--semantic-down, #34a853);
  background: rgba(52, 168, 83, 0.1);
}

.chip-skip {
  color: var(--text-tertiary);
  background: var(--bg-surface-2);
}

.result-actions {
  display: flex;
  gap: 10px;
  margin-top: 16px;
}

.result-actions .primary-btn,
.result-actions .ghost-btn {
  flex: 1;
}

.empty-card {
  margin-top: 40px;
  background: var(--bg-surface);
  border-radius: 16px;
  padding: 32px 20px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-align: center;
}

.empty-icon {
  font-size: 40px;
}

.empty-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--text-primary);
}

.empty-sub {
  font-size: 13px;
  color: var(--text-tertiary);
  margin-bottom: 8px;
}

@media (max-width: 380px) {
  .stat-grid {
    grid-template-columns: repeat(2, 1fr);
  }

  .mapping-row {
    grid-template-columns: 1fr;
  }

  .new-item-row {
    grid-template-columns: 1fr;
  }
}
</style>
