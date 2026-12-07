<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import { getBookDetailedStatistics } from '@/api/modules/book'
import type { BookStatistics } from '@/api/modules/book'
import { queryMonthItem } from '@/api/modules/monthItem'
import type { FinMonthItemRecord } from '@/api/modules/monthItem'
import { listTempItems } from '@/api/modules/tempItem'
import type { FinTemplateItem } from '@/api/modules/tempItem'
import TrendChart from '@/components/TrendChart.vue'
import PieChart from '@/components/PieChart.vue'
import PageHeader from '@/components/PageHeader.vue'
import MoneyText from '@/components/MoneyText.vue'
import ChangeText from '@/components/ChangeText.vue'
import StateView from '@/components/StateView.vue'

const route = useRoute()
const bookId = route.params.bookId as string
const bookName = (route.query.name as string) || '账簿详情'

const loading = ref(false)
const records = ref<BookStatistics[]>([])

const fetchDetail = async () => {
  loading.value = true
  try {
    const res = await getBookDetailedStatistics({ id: bookId })
    // 按时间正序排列（旧 → 新），便于折线图展示
    records.value = (res.recordList || []).sort((a, b) => {
      const ta = (a.year || 0) * 100 + (a.month || 0)
      const tb = (b.year || 0) * 100 + (b.month || 0)
      return ta - tb
    })
  } catch {
    // 拦截器已处理
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await Promise.all([fetchDetail(), fetchTemplateItems()])
  // 默认选中最新一期，加载该月账户明细用于配置分析
  if (monthOptions.value.length > 0) {
    selectedMonthKey.value = monthOptions.value[0].key
    loadMonthItems()
  }
})

const viewState = computed<'loading' | 'empty' | 'idle'>(() => {
  if (loading.value && records.value.length === 0) return 'loading'
  if (!loading.value && records.value.length === 0) return 'empty'
  return 'idle'
})

// 月份标签，如 "2024-01"
const labels = computed(() =>
  records.value.map(r => `${r.year}-${String(r.month).padStart(2, '0')}`)
)

// 资产趋势图数据（语义色用令牌，深浅色模式自动切换）
const assetDatasets = computed(() => [
  {
    label: '总资产',
    data: records.value.map(r => r.totalAsset || 0),
    color: 'var(--semantic-down)',
  },
  {
    label: '总负债',
    data: records.value.map(r => r.totalLiability || 0),
    color: 'var(--semantic-up)',
  },
  {
    label: '净资产',
    data: records.value.map(r => r.netAsset || 0),
    color: 'var(--brand)',
  },
])

// 环比同比趋势图数据
const changeDatasets = computed(() => [
  {
    label: '环比',
    data: records.value.map(r => r.monthOnMonth || 0),
    color: 'var(--brand)',
  },
  {
    label: '同比',
    data: records.value.map(r => r.yearOnYear || 0),
    color: 'var(--text-tertiary)',
  },
])

// 最新一期汇总
const latest = computed(() => {
  if (records.value.length === 0) return null
  return records.value[records.value.length - 1]
})

// ==================== 配置分析：按账户拆分的资产 / 负债环图 ====================

/** 单张环图最多展示的账户扇区数；超出部分聚合为「其他 N 项」 */
const MAX_SLICES = 8

/** 分类色令牌：资产走绿青蓝系，负债走红橙紫系（定义见 themes/light.css、dark.css） */
const ASSET_PALETTE = [
  'var(--chart-asset-1)',
  'var(--chart-asset-2)',
  'var(--chart-asset-3)',
  'var(--chart-asset-4)',
  'var(--chart-asset-5)',
  'var(--chart-asset-6)',
  'var(--chart-asset-7)',
  'var(--chart-asset-8)',
]
const LIABILITY_PALETTE = [
  'var(--chart-liability-1)',
  'var(--chart-liability-2)',
  'var(--chart-liability-3)',
  'var(--chart-liability-4)',
  'var(--chart-liability-5)',
  'var(--chart-liability-6)',
  'var(--chart-liability-7)',
  'var(--chart-liability-8)',
]

/** 模板项：提供账户名与类型（资产 / 负债 / 仅记录） */
const templateItems = ref<FinTemplateItem[]>([])
const templateItemMap = computed(() => {
  const map = new Map<string, FinTemplateItem>()
  for (const item of templateItems.value) {
    if (item.id) map.set(item.id, item)
  }
  return map
})

const fetchTemplateItems = async () => {
  try {
    const res = await listTempItems({ bookId })
    templateItems.value = Array.isArray(res) ? res : []
  } catch {
    // 拦截器已处理；模板项缺失时环图会提示「未知账户」
  }
}

/** 当前选中月份的账户明细 */
const monthRecords = ref<FinMonthItemRecord[]>([])
const compositionLoading = ref(false)
/** 快速切换月份时只采用最后一次请求的结果，避免旧响应覆盖新数据 */
let compositionSeq = 0

const monthOptions = computed(() =>
  records.value
    .filter(r => r.year && r.month)
    .map(r => ({
      key: `${r.year}-${r.month}`,
      year: r.year as number,
      month: r.month as number,
      label: `${r.year}年${r.month}月`,
    }))
    // records 已按时间正序，这里倒序让最新月份排在最前
    .reverse(),
)

const selectedMonthKey = ref('')
const selectedMonth = computed(
  () => monthOptions.value.find(option => option.key === selectedMonthKey.value) || null,
)

const loadMonthItems = async () => {
  const target = selectedMonth.value
  if (!target) return
  const seq = ++compositionSeq
  compositionLoading.value = true
  try {
    const res = await queryMonthItem({ bookId, year: target.year, month: target.month })
    if (seq !== compositionSeq) return
    monthRecords.value = Array.isArray(res) ? res : []
  } catch {
    if (seq === compositionSeq) monthRecords.value = []
  } finally {
    if (seq === compositionSeq) compositionLoading.value = false
  }
}

const selectMonth = (key: string) => {
  if (selectedMonthKey.value === key) return
  selectedMonthKey.value = key
  loadMonthItems()
}

interface MonthAccount {
  name: string
  value: number
  /** 模板项类型：-1 负债 / 0 仅记录 / 1 资产；模板项缺失时为空 */
  type?: number
  known: boolean
}

const monthAccounts = computed<MonthAccount[]>(() =>
  monthRecords.value.map(record => {
    const item = record.templateItemId ? templateItemMap.value.get(record.templateItemId) : undefined
    return {
      name: item?.itemName || '未知账户',
      value: record.itemValue ?? 0,
      type: item?.itemType,
      known: !!item,
    }
  }),
)

/** 按类型拆扇区：金额降序；金额非正不参与饼图（无法表达占比） */
const buildSlices = (type: 1 | -1) => {
  const items = monthAccounts.value
    .filter(account => account.type === type && account.value > 0)
    .sort((a, b) => b.value - a.value)

  if (items.length <= MAX_SLICES) {
    return items.map(account => ({ label: account.name, value: account.value }))
  }

  const head = items.slice(0, MAX_SLICES - 1)
  const rest = items.slice(MAX_SLICES - 1)
  return [
    ...head.map(account => ({ label: account.name, value: account.value })),
    {
      label: `其他 ${rest.length} 项`,
      value: rest.reduce((sum, account) => sum + account.value, 0),
    },
  ]
}

const assetSlices = computed(() => buildSlices(1))
const liabilitySlices = computed(() => buildSlices(-1))

/** 口径提示：仅记录账户不计入，金额非正 / 已删除账户单独说明 */
const compositionHints = computed(() => {
  const hints: string[] = []
  const recordOnly = monthAccounts.value.filter(account => account.type === 0).length
  const nonPositive = monthAccounts.value.filter(
    account => (account.type === 1 || account.type === -1) && account.value <= 0,
  ).length
  const unknown = monthAccounts.value.filter(account => !account.known).length
  if (recordOnly > 0) hints.push(`${recordOnly} 个「仅记录」账户不计入`)
  if (nonPositive > 0) hints.push(`${nonPositive} 个账户金额为 0 或负数，未展示`)
  if (unknown > 0) hints.push(`${unknown} 个账户已删除，未展示`)
  return hints
})
</script>

<template>
  <div class="book-stats-detail">
    <!-- 顶部导航 -->
    <PageHeader :title="bookName" show-back />

    <div class="page-body">
      <!-- 加载 / 空状态 -->
      <StateView
        v-if="viewState !== 'idle'"
        :state="viewState"
        empty-text="暂无统计数据"
        empty-sub="记录本月数据后可查看趋势"
        empty-icon="trending-up"
      />

      <template v-else>
        <!-- 最新一期汇总卡片 -->
        <div v-if="latest" class="summary-card">
          <div class="summary-header">
            <span class="summary-period">{{ latest.year }}年{{ latest.month }}月</span>
            <span class="summary-tag">最新</span>
          </div>
          <div class="summary-grid">
            <div class="summary-item">
              <span class="summary-label">总资产</span>
              <MoneyText :value="latest.totalAsset" size="sm" />
            </div>
            <div class="summary-item">
              <span class="summary-label">总负债</span>
              <MoneyText :value="latest.totalLiability" size="sm" />
            </div>
            <div class="summary-item">
              <span class="summary-label">净资产</span>
              <MoneyText :value="latest.netAsset" size="sm" />
            </div>
            <div class="summary-item">
              <span class="summary-label">环比</span>
              <ChangeText :value="latest.monthOnMonth" :icon="false" />
            </div>
            <div class="summary-item">
              <span class="summary-label">同比</span>
              <ChangeText :value="latest.yearOnYear" :icon="false" />
            </div>
          </div>
        </div>

        <!-- 配置分析：按账户拆分的资产 / 负债环图 -->
        <div class="chart-card composition-card">
          <div class="chart-title">配置分析</div>
          <div class="chart-subtitle">按账户拆分，颜色区分类别；「仅记录」账户不计入</div>

          <div v-if="monthOptions.length > 0" class="month-chips" role="tablist" aria-label="选择月份">
            <button
              v-for="option in monthOptions"
              :key="option.key"
              type="button"
              role="tab"
              class="month-chip"
              :class="{ 'month-chip--active': option.key === selectedMonthKey }"
              :aria-selected="option.key === selectedMonthKey"
              @click="selectMonth(option.key)"
            >
              {{ option.label }}
            </button>
          </div>

          <div v-if="compositionLoading && monthRecords.length === 0" class="composition-placeholder">
            加载中…
          </div>
          <div v-else class="composition-body" :class="{ 'is-loading': compositionLoading }">
            <div class="pie-block">
              <div class="pie-block-title">资产</div>
              <PieChart
                :segments="assetSlices"
                :palette="ASSET_PALETTE"
                center-label="总资产"
                empty-text="该月暂无资产账户金额"
              />
            </div>
            <div class="pie-block">
              <div class="pie-block-title">负债</div>
              <PieChart
                :segments="liabilitySlices"
                :palette="LIABILITY_PALETTE"
                center-label="总负债"
                empty-text="该月暂无负债账户金额"
              />
            </div>
          </div>

          <ul v-if="compositionHints.length > 0" class="composition-hints">
            <li v-for="hint in compositionHints" :key="hint">{{ hint }}</li>
          </ul>
        </div>

        <!-- 资产趋势图 -->
        <div class="chart-card">
          <div class="chart-title">资产趋势</div>
          <TrendChart :labels="labels" :datasets="assetDatasets" />
        </div>

        <!-- 环比同比趋势图 -->
        <div class="chart-card">
          <div class="chart-title">环比 / 同比变动</div>
          <div class="chart-subtitle">环比：与上月相比的变化&nbsp;&nbsp;|&nbsp;&nbsp;同比：与去年同月相比的变化</div>
          <TrendChart :labels="labels" :datasets="changeDatasets" unit="percent" />
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.book-stats-detail {
  min-height: 100vh;
  background: var(--bg-canvas);
  display: flex;
  flex-direction: column;
}

/* 页面主体 */
.page-body {
  flex: 1;
  padding: var(--space-3) var(--page-padding) 0;
  padding-bottom: calc(24px + env(safe-area-inset-bottom, 0px));
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

/* 汇总卡片 */
.summary-card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-4);
  box-shadow: var(--shadow-sm);
}
.summary-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-4);
}
.summary-period {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}
.summary-tag {
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  color: var(--brand);
  background: var(--brand-soft);
  padding: 2px 8px;
  border-radius: var(--radius-pill);
}
.summary-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: var(--space-3);
}
.summary-item {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.summary-label {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

/* 图表卡片 */
.chart-card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-3) var(--space-3) var(--space-4);
  box-shadow: var(--shadow-sm);
}
.chart-title {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
  padding: var(--space-1) var(--space-1) var(--space-2);
}

.chart-subtitle {
  font-size: var(--text-sm);
  color: var(--text-tertiary);
  padding: 0 var(--space-1) var(--space-3);
  line-height: 1.5;
}

/* ===== 配置分析：月份切换 + 双环图 ===== */
.month-chips {
  display: flex;
  gap: var(--space-2);
  overflow-x: auto;
  padding: 0 var(--space-1) var(--space-3);
  scrollbar-width: none;
}
.month-chips::-webkit-scrollbar {
  display: none;
}
.month-chip {
  flex: 0 0 auto;
  border: none;
  cursor: pointer;
  background: var(--bg-surface-2);
  color: var(--text-secondary);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
  padding: 6px 12px;
  border-radius: var(--radius-pill);
  transition: background var(--duration-fast) var(--ease-out),
    color var(--duration-fast) var(--ease-out);
}
.month-chip:active {
  opacity: 0.7;
}
.month-chip--active {
  background: var(--brand-soft);
  color: var(--brand-deep);
  font-weight: var(--weight-semibold);
}

.composition-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  transition: opacity var(--duration-fast) var(--ease-out);
}
/* 切月请求期间保留旧图，仅降低透明度，避免布局跳动 */
.composition-body.is-loading {
  opacity: 0.45;
  pointer-events: none;
}

.pie-block {
  padding: var(--space-2) 0;
}
.pie-block + .pie-block {
  border-top: 1px solid var(--separator);
}
.pie-block-title {
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  color: var(--text-secondary);
  padding: 0 var(--space-1) var(--space-2);
}

.composition-placeholder {
  height: 240px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-sm);
  color: var(--text-tertiary);
}

.composition-hints {
  list-style: none;
  margin: 0;
  padding: var(--space-2) var(--space-1) 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.composition-hints li {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
  line-height: 1.5;
}

@media (min-width: 600px) {
  .composition-body {
    flex-direction: row;
    gap: var(--space-4);
  }
  .composition-body > .pie-block {
    flex: 1;
    min-width: 0;
  }
  .composition-body > .pie-block + .pie-block {
    border-top: none;
    border-left: 1px solid var(--separator);
    padding-left: var(--space-4);
  }
}
</style>
