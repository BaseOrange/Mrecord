<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { getAnnualReport } from '@/api/modules/book'
import type { AnnualMonthHighlight, AnnualReport } from '@/api/modules/book'
import PageHeader from '@/components/PageHeader.vue'
import MoneyText from '@/components/MoneyText.vue'
import ChangeText from '@/components/ChangeText.vue'
import TrendChart from '@/components/TrendChart.vue'
import StateView from '@/components/StateView.vue'
import AppIcon from '@/components/AppIcon.vue'
import { formatDate, formatMoney, getChangeColor, getChangePrefix, getChangeText } from '@/utils/format'
import { createAnnualReportPoster } from '@/utils/reportPoster'

const route = useRoute()
const router = useRouter()

const report = ref<AnnualReport | null>(null)
const loading = ref(false)
const posterOpen = ref(false)
const posterUrl = ref('')
const posterLoading = ref(false)

/**
 * 从路由取年份；非法值交给后端兜底（后端按最近有数据年份返回）。
 */
const routeYear = (): number | undefined => {
  const raw = Number(route.query.year)
  return Number.isInteger(raw) && raw > 0 ? raw : undefined
}

const fetchReport = async () => {
  loading.value = true
  try {
    report.value = await getAnnualReport({ year: routeYear() })
  } catch {
    // 拦截器已处理；保留旧报告，避免切换年份失败时白屏
  } finally {
    loading.value = false
  }
}

onMounted(fetchReport)

// 年份切换走 query，便于分享链接 / 邮件直达
watch(
  () => route.query.year,
  (_next, prev) => {
    if (prev !== undefined && _next === prev) return
    if (route.name === 'AnnualReport') fetchReport()
  },
)

const viewState = computed<'loading' | 'empty' | 'idle'>(() => {
  if (loading.value && !report.value) return 'loading'
  if (!loading.value && (!report.value || report.value.months.length === 0)) return 'empty'
  return 'idle'
})

/** 年份标签：可用年份 + 当前报告年份（空年份也要能选回去） */
const yearOptions = computed(() => {
  const years = [...(report.value?.availableYears ?? [])]
  if (report.value && !years.includes(report.value.year)) years.unshift(report.value.year)
  return years.sort((a, b) => b - a)
})

const selectYear = (year: number) => {
  if (report.value?.year === year) return
  router.replace({ name: 'AnnualReport', query: { year: String(year) } })
}

/** 12 个月固定横轴，缺月留空，避免把「没记账」画成 0 */
const monthLabels = Array.from({ length: 12 }, (_, i) => `${i + 1}月`)

const monthSeries = (pick: (point: AnnualReport['months'][number]) => number) => {
  const series: (number | null)[] = Array(12).fill(null)
  for (const point of report.value?.months ?? []) {
    if (point.month >= 1 && point.month <= 12) series[point.month - 1] = pick(point)
  }
  return series
}

const netAssetSeries = computed(() => monthSeries(point => point.netAsset))
const assetSeries = computed(() => monthSeries(point => point.totalAsset))
const liabilitySeries = computed(() => monthSeries(point => point.totalLiability))

const netAssetDatasets = computed(() => [
  { label: '净资产', data: netAssetSeries.value, color: 'var(--brand)', fill: true },
])

const assetLiabilityDatasets = computed(() => [
  { label: '总资产', data: assetSeries.value, color: 'var(--chart-asset-1)' },
  { label: '总负债', data: liabilitySeries.value, color: 'var(--chart-liability-1)' },
])

const changeAmountText = computed(() => {
  const value = report.value?.netAssetChange ?? 0
  return `${getChangePrefix(value)}¥${formatMoney(Math.abs(value))}`
})

const annualChangeText = computed(() => {
  const value = report.value?.prevYearNetAssetEnd
  if (value === undefined || value === null) return '上年无记录'
  return `上年末 ¥${formatMoney(value)}`
})

/** 全年都在增长时「回落最多」不成立，改称「增幅最小」 */
const bestLabel = computed(() =>
  (report.value?.bestMonth?.netAssetChange ?? 0) < 0 ? '回落最少' : '增长最多',
)
const worstLabel = computed(() =>
  (report.value?.worstMonth?.netAssetChange ?? 0) >= 0 ? '增幅最小' : '回落最多',
)

const highlightText = (highlight?: AnnualMonthHighlight | null): string => {
  if (!highlight) return '—'
  const change = `${getChangePrefix(highlight.netAssetChange)}¥${formatMoney(
    Math.abs(highlight.netAssetChange),
  )}`
  if (highlight.changeRate === undefined || highlight.changeRate === null) return change
  return `${change}（${getChangeText(highlight.changeRate)}）`
}

const highlightColor = (highlight?: AnnualMonthHighlight | null): string =>
  getChangeColor(highlight?.netAssetChange ?? 0)

/** 把备注按月份聚合成时间线 */
const notesByMonth = computed(() => {
  const groups = new Map<number, AnnualReport['notes']>()
  for (const note of report.value?.notes ?? []) {
    const list = groups.get(note.month) ?? []
    list.push(note)
    groups.set(note.month, list)
  }
  return [...groups.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([month, notes]) => ({ month, notes }))
})

const printedAt = formatDate(new Date(), 'YYYY-MM-DD')

const printReport = () => window.print()

/** 打开分享长图：首次生成后缓存，手机端可直接长按保存 */
const openPoster = async () => {
  if (!report.value) return
  posterOpen.value = true
  if (posterUrl.value) return
  posterLoading.value = true
  try {
    const year = report.value.year
    const target = `${window.location.origin}${window.location.pathname.replace(/\/report.*$/, '')}/report?year=${year}`
    posterUrl.value = await createAnnualReportPoster(report.value, target)
  } finally {
    posterLoading.value = false
  }
}

const downloadPoster = () => {
  if (!posterUrl.value) return
  const link = document.createElement('a')
  link.href = posterUrl.value
  link.download = `月衡年度报告-${report.value?.year ?? ''}.png`
  link.click()
}
</script>

<template>
  <div class="report-page">
    <PageHeader title="年度报告" show-back back-path="/stats" />

    <div class="page-body report-body">
      <!-- 年份切换（打印时隐藏，年份已在封面展示） -->
      <div v-if="yearOptions.length" class="year-chips no-print" role="tablist" aria-label="选择报告年份">
        <button
          v-for="year in yearOptions"
          :key="year"
          type="button"
          role="tab"
          class="year-chip"
          :class="{ active: report?.year === year }"
          :aria-selected="report?.year === year"
          @click="selectYear(year)"
        >
          {{ year }} 年
        </button>
      </div>

      <StateView
        v-if="viewState !== 'idle'"
        :state="viewState"
        :empty-text="report ? `${report.year} 年暂无月度记录` : '暂无年度数据'"
        empty-sub="记录月度数据后，这里会生成你的年度财务报告"
        empty-icon="calendar-days"
      />

      <template v-else-if="report">
        <!-- 封面 -->
        <section class="cover">
          <div class="cover-eyebrow">月衡 · 年度财务报告</div>
          <div class="cover-year numeric">{{ report.year }}</div>
          <p class="cover-sub">
            在册账簿 {{ report.bookCount }} 本 · 记录 {{ report.recordedMonths }} 个月
            <template v-if="report.itemCount"> · {{ report.itemCount }} 条明细</template>
          </p>
        </section>

        <!-- 核心数字 -->
        <section class="card hero-card">
          <span class="card-label">年末净资产</span>
          <MoneyText :value="report.netAssetEnd" size="hero" />

          <div class="hero-change">
            <span class="hero-change-label">较年初</span>
            <span class="numeric hero-change-amount" :style="{ color: getChangeColor(report.netAssetChange) }">
              {{ changeAmountText }}
            </span>
            <ChangeText :value="report.netAssetChangeRate" />
          </div>

          <div class="hero-grid">
            <div class="hero-grid-item">
              <span class="grid-label">年末总资产</span>
              <MoneyText :value="report.totalAssetEnd" size="md" />
            </div>
            <div class="hero-grid-item">
              <span class="grid-label">年末总负债</span>
              <MoneyText :value="report.totalLiabilityEnd" size="md" />
            </div>
            <div class="hero-grid-item">
              <span class="grid-label">较上年末</span>
              <ChangeText :value="report.netAssetYoy" />
              <span class="grid-sub">{{ annualChangeText }}</span>
            </div>
            <div class="hero-grid-item">
              <span class="grid-label">记账覆盖</span>
              <span class="grid-strong numeric">{{ report.recordedMonths }} / 12 个月</span>
            </div>
          </div>
        </section>

        <!-- 净资产走势 -->
        <section class="card">
          <div class="section-head">
            <h2 class="section-title">净资产走势</h2>
            <span class="section-sub">缺月留空，不按 0 计算</span>
          </div>
          <TrendChart :labels="monthLabels" :datasets="netAssetDatasets" />
        </section>

        <!-- 资产负债对比 -->
        <section class="card">
          <div class="section-head">
            <h2 class="section-title">资产与负债</h2>
            <span class="section-sub">年末资产 {{ formatMoney(report.totalAssetEnd) }}</span>
          </div>
          <TrendChart :labels="monthLabels" :datasets="assetLiabilityDatasets" />
        </section>

        <!-- 年度高光 -->
        <section class="card">
          <div class="section-head">
            <h2 class="section-title">年度高光</h2>
            <span class="section-sub">按相邻有记录月份比较</span>
          </div>
          <div class="highlight-grid">
            <div class="highlight-item">
              <span class="highlight-label">{{ bestLabel }}</span>
              <span class="highlight-month numeric">{{ report.bestMonth ? `${report.bestMonth.month} 月` : '—' }}</span>
              <span class="highlight-value numeric" :style="{ color: highlightColor(report.bestMonth) }">
                {{ highlightText(report.bestMonth) }}
              </span>
            </div>
            <div class="highlight-item">
              <span class="highlight-label">{{ worstLabel }}</span>
              <span class="highlight-month numeric">{{ report.worstMonth ? `${report.worstMonth.month} 月` : '—' }}</span>
              <span class="highlight-value numeric" :style="{ color: highlightColor(report.worstMonth) }">
                {{ highlightText(report.worstMonth) }}
              </span>
            </div>
          </div>
        </section>

        <!-- 年度备注 -->
        <section class="card">
          <div class="section-head">
            <h2 class="section-title">年度备注</h2>
            <span class="section-sub">{{ report.notes.length }} 条</span>
          </div>
          <ol v-if="notesByMonth.length" class="note-list">
            <li v-for="group in notesByMonth" :key="group.month" class="note-group">
              <span class="note-month numeric">{{ group.month }} 月</span>
              <div class="note-items">
                <p v-for="note in group.notes" :key="`${note.bookId}-${note.month}`" class="note-item">
                  <span class="note-book">{{ note.bookName }}</span>
                  <span class="note-text">{{ note.note }}</span>
                </p>
              </div>
            </li>
          </ol>
          <p v-else class="muted-line">这一年没有留下备注</p>
        </section>

        <!-- 账簿拆分 -->
        <section class="card">
          <div class="section-head">
            <h2 class="section-title">账簿拆分</h2>
            <span class="section-sub">按年末净资产排序</span>
          </div>
          <ul v-if="report.books.length" class="book-list">
            <li v-for="book in report.books" :key="book.bookId" class="book-row">
              <div class="book-main">
                <span class="book-name">{{ book.bookName }}</span>
                <span class="book-sub">记录 {{ book.recordedMonths }} 个月</span>
              </div>
              <div class="book-values">
                <MoneyText :value="book.netAssetEnd" size="md" />
                <span class="book-sub">
                  资产 {{ formatMoney(book.totalAssetEnd) }} · 负债 {{ formatMoney(book.totalLiabilityEnd) }}
                </span>
              </div>
            </li>
          </ul>
          <p v-else class="muted-line">该年份没有可拆分的账簿记录</p>
        </section>

        <footer class="report-footer">
          <span>月衡 Mrecord · 生成于 {{ printedAt }}</span>
          <span v-if="report.startMonth && report.endMonth">
            数据区间 {{ report.startMonth }} 月 — {{ report.endMonth }} 月
          </span>
        </footer>

        <!-- 操作区（不打印） -->
        <div class="report-actions no-print">
          <button type="button" class="action-btn" @click="printReport">
            <AppIcon name="printer" :size="16" />
            打印 / 存为 PDF
          </button>
          <button type="button" class="action-btn primary" :disabled="posterLoading" @click="openPoster">
            <AppIcon name="share" :size="16" />
            {{ posterLoading ? '生成中…' : '分享长图' }}
          </button>
        </div>
      </template>
    </div>

    <!-- 长图预览 -->
    <div v-if="posterOpen" class="poster-overlay no-print" role="dialog" aria-modal="true" aria-label="年度报告长图">
      <div class="poster-panel">
        <div class="poster-head">
          <span class="poster-title">分享长图</span>
          <button type="button" class="poster-close" aria-label="关闭" @click="posterOpen = false">
            <AppIcon name="x" :size="18" />
          </button>
        </div>
        <div class="poster-body">
          <div v-if="posterLoading" class="poster-loading">正在生成长图…</div>
          <img v-else-if="posterUrl" class="poster-image" :src="posterUrl" alt="年度报告长图" />
        </div>
        <div class="poster-actions">
          <button type="button" class="action-btn" @click="posterOpen = false">关闭</button>
          <button type="button" class="action-btn primary" :disabled="!posterUrl" @click="downloadPoster">
            <AppIcon name="download" :size="16" />
            保存图片
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.report-page {
  min-height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--bg-canvas);
}

.page-body {
  flex: 1;
  padding: var(--space-3) var(--page-padding) calc(24px + env(safe-area-inset-bottom, 0px));
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

/* 年份切换 */
.year-chips {
  display: flex;
  gap: 8px;
  overflow-x: auto;
  padding: 2px 0;
  scrollbar-width: none;
}
.year-chips::-webkit-scrollbar {
  display: none;
}
.year-chip {
  flex: none;
  border: 1px solid var(--separator);
  background: var(--bg-surface);
  color: var(--text-secondary);
  border-radius: 999px;
  padding: 7px 16px;
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  transition: all 0.18s ease;
}
.year-chip.active {
  background: var(--brand);
  border-color: var(--brand);
  color: #fff;
  font-weight: var(--weight-semibold);
}

/* 封面 */
.cover {
  padding: 14px 4px 2px;
  text-align: center;
}
.cover-eyebrow {
  font-size: var(--text-xs);
  letter-spacing: 0.18em;
  color: var(--text-tertiary);
  text-transform: uppercase;
}
.cover-year {
  font-size: 56px;
  font-weight: var(--weight-bold);
  line-height: 1.15;
  color: var(--text-primary);
  margin-top: 4px;
}
.cover-sub {
  margin-top: 2px;
  font-size: var(--text-sm);
  color: var(--text-secondary);
}

/* 卡片 */
.card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-4);
  box-shadow: var(--shadow-sm);
}
.card-label {
  font-size: var(--text-sm);
  color: var(--text-secondary);
}
.hero-card {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.hero-change {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 6px;
  font-size: var(--text-sm);
}
.hero-change-label {
  color: var(--text-secondary);
}
.hero-change-amount {
  font-weight: var(--weight-semibold);
}
.hero-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  margin-top: 16px;
  padding-top: 16px;
  border-top: 1px solid var(--separator);
}
.hero-grid-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.grid-label {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.grid-sub {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.grid-strong {
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}

/* 区块标题 */
.section-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 6px;
}
.section-title {
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
  margin: 0;
}
.section-sub {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

/* 高光 */
.highlight-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  margin-top: 8px;
}
.highlight-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px;
  border-radius: var(--radius-md);
  background: var(--bg-elevated, var(--bg-surface));
  border: 1px solid var(--separator);
}
.highlight-label {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.highlight-month {
  font-size: var(--text-lg);
  font-weight: var(--weight-bold);
  color: var(--text-primary);
}
.highlight-value {
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

/* 备注 */
.note-list {
  list-style: none;
  margin: 8px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.note-group {
  display: grid;
  grid-template-columns: 44px 1fr;
  gap: 10px;
}
.note-month {
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  color: var(--brand);
  padding-top: 1px;
}
.note-items {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.note-item {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text-primary);
  line-height: 1.5;
}
.note-book {
  color: var(--text-tertiary);
  margin-right: 6px;
}
.note-text {
  white-space: pre-wrap;
  word-break: break-word;
}

/* 账簿拆分 */
.book-list {
  list-style: none;
  margin: 8px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
}
.book-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 0;
  border-bottom: 1px solid var(--separator);
}
.book-row:last-child {
  border-bottom: none;
  padding-bottom: 0;
}
.book-main,
.book-values {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.book-values {
  align-items: flex-end;
  text-align: right;
}
.book-name {
  font-size: var(--text-md);
  font-weight: var(--weight-medium);
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.book-sub {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.muted-line {
  margin: 10px 0 0;
  font-size: var(--text-sm);
  color: var(--text-tertiary);
}

.report-footer {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 8px 0 4px;
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

/* 操作区 */
.report-actions {
  display: flex;
  gap: 10px;
}
.action-btn {
  flex: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 12px;
  border-radius: var(--radius-md);
  border: 1px solid var(--separator);
  background: var(--bg-surface);
  color: var(--text-primary);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
}
.action-btn.primary {
  background: var(--brand);
  border-color: var(--brand);
  color: #fff;
}
.action-btn:disabled {
  opacity: 0.6;
}

/* 长图弹层 */
.poster-overlay {
  position: fixed;
  inset: 0;
  z-index: 2000;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}
.poster-panel {
  width: min(100%, 420px);
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  overflow: hidden;
}
.poster-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 16px;
  border-bottom: 1px solid var(--separator);
}
.poster-title {
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}
.poster-close {
  border: none;
  background: transparent;
  color: var(--text-secondary);
  padding: 4px;
}
.poster-body {
  flex: 1;
  overflow-y: auto;
  padding: 12px;
  background: var(--bg-canvas);
}
.poster-image {
  display: block;
  width: 100%;
  border-radius: 12px;
  box-shadow: var(--shadow-md);
}
.poster-loading {
  padding: 60px 0;
  text-align: center;
  color: var(--text-secondary);
  font-size: var(--text-sm);
}
.poster-actions {
  display: flex;
  gap: 10px;
  padding: 12px 16px calc(12px + env(safe-area-inset-bottom, 0px));
  border-top: 1px solid var(--separator);
}

/* ==================== 打印 / 存 PDF ==================== */
@media print {
  :global(body) {
    background: #fff !important;
  }
  :global(.page-header),
  :global(.tab-bar) {
    display: none !important;
  }
  .no-print {
    display: none !important;
  }
  .report-page {
    background: #fff;
  }
  .page-body {
    padding: 0;
    gap: 12px;
  }
  .card {
    box-shadow: none;
    border: 1px solid #ddd;
    break-inside: avoid;
    page-break-inside: avoid;
  }
  .cover {
    padding-top: 0;
  }
  .cover-year {
    font-size: 44px;
  }
  .highlight-item,
  .note-group,
  .book-row {
    break-inside: avoid;
  }
  .report-footer {
    padding-top: 4px;
  }
  @page {
    size: A4;
    margin: 14mm;
  }
}
</style>
