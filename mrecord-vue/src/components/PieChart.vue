<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { Chart, DoughnutController, ArcElement, Tooltip } from 'chart.js'
import { useThemeStore } from '@/stores/theme'
import { useMoneyMasking } from '@/composables/useMoneyMasking'
import { formatMoney, MASKED_AMOUNT } from '@/utils/format'
import MoneyText from '@/components/MoneyText.vue'

Chart.register(DoughnutController, ArcElement, Tooltip)

/** 一个扇区：按账户拆分时 label 为账户名，聚合项为「其他 N 项」 */
interface Segment {
  label: string
  value: number
}

const props = withDefaults(
  defineProps<{
    segments: Segment[]
    /** 分类色令牌（var(--chart-xxx-1)…），按扇区顺序取用；长度应与扇区上限一致 */
    palette: string[]
    /** 环心文案，如「总资产」 */
    centerLabel: string
    /** 无数据时的占位文案 */
    emptyText?: string
  }>(),
  { emptyText: '暂无数据' },
)

const themeStore = useThemeStore()
const masked = useMoneyMasking()

const canvasRef = ref<HTMLCanvasElement | null>(null)
let chartInstance: Chart | null = null

const total = computed(() => props.segments.reduce((sum, s) => sum + s.value, 0))

/** 百分比文案：非零但不足 0.1% 时显示「<0.1%」，避免聚合项显示成 0.0% */
const percentText = (val: number): string => {
  if (total.value <= 0) return '--'
  const pct = (val / total.value) * 100
  if (pct > 0 && pct < 0.1) return '<0.1%'
  return `${pct.toFixed(1)}%`
}

/**
 * 解析颜色：支持 var(--xxx) 形式的令牌，运行时从 documentElement 读取计算值。
 * 与 TrendChart 一样，页面层只传令牌，深浅色模式自动跟随。
 */
const resolveColor = (input: string): string => {
  const match = /^var\((--[\w-]+)\)$/.exec(input.trim())
  if (!match) return input
  return getComputedStyle(document.documentElement).getPropertyValue(match[1]).trim() || input
}

const renderChart = () => {
  if (!canvasRef.value) return

  if (chartInstance) {
    chartInstance.destroy()
    chartInstance = null
  }

  if (props.segments.length === 0 || total.value <= 0) return

  const ctx = canvasRef.value.getContext('2d')
  if (!ctx) return

  const surfaceColor = resolveColor('var(--bg-surface)')
  const onSurfaceColor = resolveColor('var(--text-primary)')
  const legendColor = resolveColor('var(--text-secondary)')

  chartInstance = new Chart(ctx, {
    type: 'doughnut',
    data: {
      labels: props.segments.map(s => s.label),
      datasets: [
        {
          data: props.segments.map(s => s.value),
          backgroundColor: props.segments.map((_, i) => resolveColor(props.palette[i] || props.palette[props.palette.length - 1])),
          borderColor: surfaceColor,
          borderWidth: 2,
          hoverOffset: 4,
        },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      cutout: '64%',
      plugins: {
        legend: { display: false },
        tooltip: {
          backgroundColor: surfaceColor,
          titleColor: onSurfaceColor,
          bodyColor: legendColor,
          titleFont: { size: 12 },
          bodyFont: { size: 12 },
          padding: 10,
          cornerRadius: 8,
          displayColors: true,
          callbacks: {
            label: (ctx) => {
              const value = typeof ctx.parsed === 'number' ? ctx.parsed : 0
              const pct = percentText(value)
              if (masked.value) return `${MASKED_AMOUNT}（${pct}）`
              return `¥${formatMoney(value)}（${pct}）`
            },
          },
        },
      },
    },
  })
}

onMounted(() => {
  renderChart()
})

onUnmounted(() => {
  if (chartInstance) {
    chartInstance.destroy()
    chartInstance = null
  }
})

watch(
  () => [props.segments, props.palette],
  () => {
    nextTick(renderChart)
  },
  { deep: true },
)

// 主题切换时重渲染，让扇区颜色随深浅色模式变化
watch(
  () => themeStore.resolved,
  () => {
    nextTick(renderChart)
  },
)

// 金额隐藏 / 显示时重渲染：tooltip 与图例金额都要即时切换
watch(
  () => masked.value,
  () => {
    nextTick(renderChart)
  },
)
</script>

<template>
  <div class="pie-chart">
    <div v-if="segments.length === 0 || total <= 0" class="pie-empty">
      {{ emptyText }}
    </div>
    <template v-else>
      <div class="pie-canvas-wrap">
        <canvas ref="canvasRef"></canvas>
        <div class="pie-center">
          <span class="pie-center-label">{{ centerLabel }}</span>
          <MoneyText :value="total" size="lg" />
        </div>
      </div>
      <ul class="pie-legend">
        <li v-for="(segment, index) in segments" :key="segment.label" class="pie-legend-item">
          <span
            class="pie-dot"
            :style="{ background: palette[index] || palette[palette.length - 1] }"
            aria-hidden="true"
          ></span>
          <span class="pie-label">{{ segment.label }}</span>
          <span class="pie-percent numeric">{{ percentText(segment.value) }}</span>
          <MoneyText :value="segment.value" size="sm" />
        </li>
      </ul>
    </template>
  </div>
</template>

<style scoped>
.pie-chart {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.pie-canvas-wrap {
  position: relative;
  width: 100%;
  height: 200px;
}

/* 环心合计：不拦截鼠标，保证 tooltip 正常触发 */
.pie-center {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  pointer-events: none;
}

.pie-center-label {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

/* 环心金额随屏宽收缩，避免窄屏下长金额溢出圆环 */
.pie-center :deep(.money-text--lg) {
  font-size: clamp(16px, 5vw, 22px);
}

.pie-empty {
  height: 200px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-sm);
  color: var(--text-tertiary);
}

.pie-legend {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.pie-legend-item {
  display: grid;
  grid-template-columns: 8px minmax(0, 1fr) auto auto;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-sm);
}

.pie-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}

.pie-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-primary);
}

.pie-percent {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
</style>
