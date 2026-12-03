<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import { Snackbar } from '@varlet/ui'
import { listTempItems } from '@/api/modules/tempItem'
import type { FinTemplateItem } from '@/api/modules/tempItem'
import { queryMonthItem, updateMonthItem } from '@/api/modules/monthItem'
import type { FinMonthItemRecord } from '@/api/modules/monthItem'
import { getYearRecordList } from '@/api/modules/monthRecord'
import type { FinMonthRecord } from '@/api/modules/monthRecord'
import { getChangeText, getChangeColor, roundMoney } from '@/utils/format'
import { useMoneyDisplay } from '@/composables/useMoneyDisplay'
import { debugLog, debugWarn } from '@/utils/debug'
import PageHeader from '@/components/PageHeader.vue'
import MoneyText from '@/components/MoneyText.vue'
import StateView from '@/components/StateView.vue'
import AppIcon from '@/components/AppIcon.vue'
// 图标雪碧图以模块方式引入，Vite 会自动拼上 BASE_URL 并加内容哈希，
// 保证飞牛网关模式（--base=/app/mrecord-fnos/）下路径正确（D2）
import iconsUrl from '@/../public/icons.svg'

const route = useRoute()

const bookId = route.params.bookId as string
const bookName = (route.query.name as string) || ''
const { privacy, displayMoney } = useMoneyDisplay()
// 隐私模式下聚焦的输入项：聚焦期间显示真实值，失焦后重新遮蔽
const focusedAmountId = ref<string | null>(null)
const initYear = route.query.year ? Number(route.query.year) : new Date().getFullYear()
const initMonth = route.query.month ? Number(route.query.month) : new Date().getMonth() + 1

// ---- 年月选择 ----
const currentYear = ref(initYear)
const currentMonth = ref(initMonth)
const showMonthPicker = ref(false)

// 生成年月选项（当前年前后3年）
const yearOptions = computed(() => {
  const now = new Date().getFullYear()
  const years: number[] = []
  for (let y = now + 1; y >= now - 5; y--) years.push(y)
  return years
})

const monthOptions = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]

const monthLabel = computed(() => `${currentYear.value}年${currentMonth.value}月`)

// ---- 数据加载 ----
const loading = ref(false)
const saving = ref(false)
const templateItems = ref<FinTemplateItem[]>([])
const existingRecords = ref<FinMonthItemRecord[]>([])

// 每个模板项对应的输入金额
const itemValues = ref<Record<string, string>>({})

/** 某项金额是否需要在输入框里遮蔽（隐私模式、未聚焦、且有值） */
const isAmountMasked = (id?: string): boolean => {
  if (!id || !privacy.hidden || focusedAmountId.value === id) return false
  const val = itemValues.value[id]
  return val !== undefined && val !== null && String(val) !== ''
}

// 本月备注（为什么多赚了 / 多花了）
const note = ref('')

// 该账簿全部月度汇总（用于对比上月 / 去年同月，以及回填本月已存备注）
const monthRecords = ref<FinMonthRecord[]>([])

// MR-01：本月为空时沿用上月余额。记录「来源月份」，用于提示条与「清空重填」。
const carriedOver = ref<{ year: number; month: number } | null>(null)
// 脏数据检测的基线：本月已存值，或沿用上月后的初始值；用户改动后才算 dirty
const baselineValues = ref<Record<string, string>>({})
const baselineNote = ref('')

// MR-05：保存前与上月对比，识别疑似输错（多敲 0、误清空）的项。
// 不阻断 API，只在有明显异常时弹确认，用户可选择返回修改或确认无误。
interface AmountAnomaly {
  name: string
  prev: number
  current: number
  diff: number
}
// 上月明细，fetchData 时缓存；首次使用 / 上月无数据时为空，不做异常校验
const prevMonthRecords = ref<FinMonthItemRecord[]>([])
const amountAnomalies = ref<AmountAnomaly[]>([])
const showAnomalyConfirm = ref(false)
// 已构建但等待用户确认的提交列表，避免确认后重复构建
const pendingItemList = ref<FinMonthItemRecord[] | null>(null)

// 异常判定阈值：绝对差额 > 1000 且变化幅度 > 30%；或上月非 0、本月为 0
const ANOMALY_DIFF_THRESHOLD = 1000
const ANOMALY_RATE_THRESHOLD = 0.3

const carriedOverLabel = computed(() =>
  carriedOver.value
    ? `${carriedOver.value.year}-${String(carriedOver.value.month).padStart(2, '0')}`
    : ''
)

// 按类型分组模板项（防御性过滤 null：后端 LEFT JOIN 在无模板时可能返回 [null]）
const assetItems = computed(() => templateItems.value.filter(i => i && i.itemType === 1).sort((a, b) => Number(a.sort || 0) - Number(b.sort || 0)))
const liabilityItems = computed(() => templateItems.value.filter(i => i && i.itemType === -1).sort((a, b) => Number(a.sort || 0) - Number(b.sort || 0)))
const ignoreItems = computed(() => templateItems.value.filter(i => i && i.itemType === 0).sort((a, b) => Number(a.sort || 0) - Number(b.sort || 0)))

// 解析输入框金额：空/非法 → 0，并按后端 round_money 舍入到分（B7）。
// 负号与科学计数法不在此拦截，由保存时的 isValidAmount 统一校验（B8）。
const parseAmount = (raw: string | undefined): number => {
  const val = parseFloat(raw || '0')
  if (isNaN(val)) return 0
  return roundMoney(val)
}

// 金额输入校验：空值合法（视为 0）；非空时只接受非负的纯小数（拒绝 -5、1e3 等，B8）
// 注意：输入框 type="number" 时 v-model 会自动把值转成数字（如 1 而非 "1"），
// 因此参数可能是 number，必须先 String() 转换再 trim，否则数字调 .trim() 抛 TypeError
const isValidAmount = (raw: string | number | undefined | null): boolean => {
  if (raw === undefined || raw === null || raw === '') return true
  return /^\d*\.?\d*$/.test(String(raw).trim())
}

// 实时汇总（累加的是与后端一致的「分」级值，避免浮点误差）
const totalAsset = computed(() => {
  return assetItems.value.reduce((sum, item) => sum + parseAmount(itemValues.value[item.id!]), 0)
})
const totalLiability = computed(() => {
  return liabilityItems.value.reduce((sum, item) => sum + parseAmount(itemValues.value[item.id!]), 0)
})
const netAsset = computed(() => totalAsset.value - totalLiability.value)

// ---- 环比 / 同比对比 ----

// 按 `${year}-${month}` 索引月度汇总，便于查找上月与去年同月
const recordIndex = computed(() => {
  const map = new Map<string, FinMonthRecord>()
  for (const r of monthRecords.value) {
    if (r.year && r.month) map.set(`${r.year}-${r.month}`, r)
  }
  return map
})

// 上月汇总 key（跨年时落到去年 12 月）
const prevMonthKey = computed(() => {
  const y = currentYear.value
  const m = currentMonth.value
  return m === 1 ? `${y - 1}-12` : `${y}-${m - 1}`
})

// 去年同月汇总 key
const lastYearKey = computed(() => `${currentYear.value - 1}-${currentMonth.value}`)

// 本月净资产（实时，随输入变动）与上月净资产的差额，null 表示上月无数据
const momAmount = computed(() => {
  const prev = recordIndex.value.get(prevMonthKey.value)
  if (!prev || prev.netAsset === undefined || prev.netAsset === null) return null
  return netAsset.value - prev.netAsset
})

// 本月净资产与去年同月净资产的差额
const yoyAmount = computed(() => {
  const prev = recordIndex.value.get(lastYearKey.value)
  if (!prev || prev.netAsset === undefined || prev.netAsset === null) return null
  return netAsset.value - prev.netAsset
})

// 增长率（百分比），分母为 0 或无数据时返回 null
const growthRate = (cur: number, base: number | undefined | null): number | null => {
  if (base === undefined || base === null || base === 0) return null
  return ((cur - base) / Math.abs(base)) * 100
}

const momRate = computed(() => {
  const prev = recordIndex.value.get(prevMonthKey.value)
  return growthRate(netAsset.value, prev?.netAsset)
})

const yoyRate = computed(() => {
  const prev = recordIndex.value.get(lastYearKey.value)
  return growthRate(netAsset.value, prev?.netAsset)
})

// 差额描述：多攒了 / 多花了 / 持平 / 无数据
const deltaText = (val: number | null, emptyText: string, flatText: string) => {
  if (val === null) return emptyText
  if (val === 0) return flatText
  return (val > 0 ? '多攒了 ' : '多花了 ') + displayMoney(Math.abs(val))
}

const momText = computed(() => deltaText(momAmount.value, '上月暂无数据', '与上月持平'))
const yoyText = computed(() => deltaText(yoyAmount.value, '去年同月暂无数据', '与去年同月持平'))

// 备注输入框的动态提示：根据本月与上月的对比引导用户记录原因
const noteHint = computed(() => {
  const d = momAmount.value
  if (d !== null && d > 0) return `本月比上月多攒了 ${displayMoney(Math.abs(d))} 元，写下原因吧～`
  if (d !== null && d < 0) return `本月比上月多花了 ${displayMoney(Math.abs(d))} 元，写下原因吧～`
  return '记录本月财务小结，比如大额收支的原因'
})

// ---- 数据拉取 ----
const fetchData = async () => {
  loading.value = true
  // 上月按自然月回退：1 月取上一年 12 月（MR-01）
  const prevYear = currentMonth.value === 1 ? currentYear.value - 1 : currentYear.value
  const prevMonth = currentMonth.value === 1 ? 12 : currentMonth.value - 1

  // 请求独立处理：模板项为空时后端会抛 14301 异常，不应阻塞其他请求，也不应让 loading 卡住
  const [tplRes, recRes, yearRes, prevRes] = await Promise.allSettled([
    listTempItems({ bookId }),
    queryMonthItem({ bookId, year: currentYear.value, month: currentMonth.value }),
    getYearRecordList({ bookId }),
    queryMonthItem({ bookId, year: prevYear, month: prevMonth })
  ])
  // 归档项不进入新月份录入表单；历史月份明细与汇总仍由后端统计（MR-02）
  templateItems.value = tplRes.status === 'fulfilled' && Array.isArray(tplRes.value)
    ? tplRes.value.filter((x): x is FinTemplateItem => x != null && x.archived !== 1)
    : []
  existingRecords.value = recRes.status === 'fulfilled' && Array.isArray(recRes.value) ? recRes.value.filter((x): x is FinMonthItemRecord => x != null) : []
  monthRecords.value = yearRes.status === 'fulfilled' && Array.isArray(yearRes.value) ? yearRes.value.filter((x): x is FinMonthRecord => x != null) : []
  const prevRecords = prevRes.status === 'fulfilled' && Array.isArray(prevRes.value) ? prevRes.value.filter((x): x is FinMonthItemRecord => x != null) : []
  prevMonthRecords.value = prevRecords

  // [MR-SAVE] 调试日志（默认关闭）：记录数据加载结果，排查模板项加载失败时可用
  debugLog('[MR-SAVE] fetchData 结果:',
    'templateItems=', templateItems.value.length,
    'existingRecords=', existingRecords.value.length,
    'prevRecords=', prevRecords.length,
    'tplRes=', tplRes.status, tplRes.status === 'rejected' ? String(tplRes.reason) : '',
    'recRes=', recRes.status,
    'bookId=', JSON.stringify(bookId))

  const values: Record<string, string> = {}
  const prevMap = new Map(prevRecords.map(r => [r.templateItemId, r]))

  if (existingRecords.value.length > 0) {
    // 本月已有记录：以本月数据为准，不覆盖
    for (const r of existingRecords.value) {
      if (r.templateItemId && r.itemValue !== undefined && r.itemValue !== null) {
        values[r.templateItemId] = String(r.itemValue)
      }
    }
    carriedOver.value = null
  } else {
    // 本月为空：按模板项匹配上月值；新增项无上月记录则留空
    let carriedCount = 0
    for (const item of templateItems.value) {
      if (!item?.id) continue
      const prevRecord = prevMap.get(item.id)
      if (prevRecord && prevRecord.itemValue !== undefined && prevRecord.itemValue !== null) {
        values[item.id] = String(prevRecord.itemValue)
        carriedCount++
      }
    }
    carriedOver.value = carriedCount > 0 ? { year: prevYear, month: prevMonth } : null
  }

  itemValues.value = values
  baselineValues.value = { ...values }

  // 回填本月已保存的备注
  const curRecord = recordIndex.value.get(`${currentYear.value}-${currentMonth.value}`)
  note.value = curRecord?.note ?? ''
  baselineNote.value = note.value

  loading.value = false
}

/** 清空沿用上月带出的金额，提示条消失。 */
const clearCarriedOver = () => {
  itemValues.value = {}
  carriedOver.value = null
}

onMounted(() => {
  fetchData()
})

// 选择器内的草稿：确定时才写入 currentYear/currentMonth，
// 否则点了别的月份再按「取消」也会让头部标签错位（I7）
const pickerYear = ref(initYear)
const pickerMonth = ref(initMonth)

const openMonthPicker = () => {
  pickerYear.value = currentYear.value
  pickerMonth.value = currentMonth.value
  showMonthPicker.value = true
}

// ---- I6：脏数据检测（未保存的金额或备注） ----
const isDirty = computed(() => {
  // 对比基线：本月已存值或沿用上月的初始值；统一 String() 避免 number/string 误判
  for (const item of templateItems.value) {
    if (!item?.id) continue
    if (String(itemValues.value[item.id] ?? '') !== String(baselineValues.value[item.id] ?? '')) return true
  }
  // 对比备注
  return note.value !== baselineNote.value
})

// 切换月份前确认
const showSwitchConfirm = ref(false)
const pendingYear = ref(0)
const pendingMonth = ref(0)

// 切换年月
const confirmMonthPick = () => {
  showMonthPicker.value = false
  if (isDirty.value) {
    pendingYear.value = pickerYear.value
    pendingMonth.value = pickerMonth.value
    showSwitchConfirm.value = true
    return
  }
  currentYear.value = pickerYear.value
  currentMonth.value = pickerMonth.value
  fetchData()
}

const confirmSwitchMonth = () => {
  showSwitchConfirm.value = false
  currentYear.value = pendingYear.value
  currentMonth.value = pendingMonth.value
  fetchData()
}

// ---- 保存 ----
/** 构建整月提交列表；金额格式非法时提示并返回 null（MR-05 之前的 B8 校验）。 */
const buildItemList = (): FinMonthItemRecord[] | null => {
  // 后端 updateMonthItem 会在同一事务内按 id 有无自动执行「更新已有项 / 插入新增项」
  // （Rust: fin_month_item_record.rs 的 update 分支；Java: insertOrUpdateSelective），
  // 因此整月保存合并为单次请求，同事务原子提交，不存在「部分成功」的中间态。
  const existingMap = new Map(existingRecords.value.map(r => [r.templateItemId, r]))
  const itemList: FinMonthItemRecord[] = []
  for (const item of templateItems.value) {
    if (!item || !item.id) continue
    const raw = itemValues.value[item.id]
    // B8：拦截负数 / 科学计数法等非法输入，不静默钳制，明确提示用户修正
    if (!isValidAmount(raw)) {
      debugWarn('[MR-SAVE] 金额校验未通过，中止本次保存')
      Snackbar.warning(`「${item.itemName || '记账项'}」的金额格式不正确，请输入非负数`)
      return null
    }
    // B7：提交值按后端 round_money 舍入到分，与落库值一致
    const record: FinMonthItemRecord = {
      bookId,
      year: currentYear.value,
      month: currentMonth.value,
      templateItemId: item.id,
      itemValue: raw === '' || raw === undefined ? 0 : roundMoney(parseFloat(raw)),
    }
    // 已有记录补上 id → 走更新；无 id → 走插入
    const existing = existingMap.get(item.id)
    if (existing?.id) record.id = existing.id
    itemList.push(record)
  }

  // MR-02：本月已存在、但模板项已归档的记录不在表单展示；保存时原样带回，
  // 否则后端按本次提交重算当月汇总，会把归档项的金额从统计里丢掉。
  const activeTemplateIds = new Set(
    templateItems.value.map(item => item.id).filter((id): id is string => !!id)
  )
  for (const record of existingRecords.value) {
    if (record.templateItemId && record.id && !activeTemplateIds.has(record.templateItemId)) {
      itemList.push({ ...record, bookId, year: currentYear.value, month: currentMonth.value })
    }
  }
  return itemList
}

/** 与上月明细对比，返回疑似输错的项；上月无数据时返回空数组（MR-05）。 */
const collectAmountAnomalies = (): AmountAnomaly[] => {
  if (prevMonthRecords.value.length === 0) return []
  const prevMap = new Map(
    prevMonthRecords.value
      .filter(r => r.templateItemId)
      .map(r => [r.templateItemId as string, r])
  )
  const list: AmountAnomaly[] = []
  for (const item of templateItems.value) {
    if (!item?.id) continue
    const prev = prevMap.get(item.id)
    if (!prev || prev.itemValue === undefined || prev.itemValue === null) continue
    const prevValue = Number(prev.itemValue)
    const currentValue = parseAmount(itemValues.value[item.id])
    const diff = roundMoney(currentValue - prevValue)
    // 上月非 0、本月清空为 0：无论差额大小都提醒，避免误清空
    const zeroed = prevValue !== 0 && currentValue === 0
    if (zeroed) {
      list.push({ name: item.itemName || '记账项', prev: prevValue, current: currentValue, diff })
      continue
    }
    // 绝对差额超过阈值，且变化幅度超过 30%；上月为 0 时只要新增额超过阈值也提醒
    const rate = prevValue === 0 ? Infinity : Math.abs(diff) / Math.abs(prevValue)
    if (Math.abs(diff) > ANOMALY_DIFF_THRESHOLD && rate > ANOMALY_RATE_THRESHOLD) {
      list.push({ name: item.itemName || '记账项', prev: prevValue, current: currentValue, diff })
    }
  }
  return list
}

/** 调用保存接口并刷新页面数据。 */
const persistItemList = async (itemList: FinMonthItemRecord[]) => {
  // 单次请求完成整月保存，note 只随本次请求提交一次
  debugLog('[MR-SAVE] 即将调用 updateMonthItem, bookId=', JSON.stringify(bookId), 'year=', currentYear.value, 'month=', currentMonth.value)
  const saveRes = await updateMonthItem({
    bookId,
    year: currentYear.value,
    month: currentMonth.value,
    itemList,
    note: note.value,
  })
  debugLog('[MR-SAVE] updateMonthItem 返回:', JSON.stringify(saveRes))
  Snackbar.success('保存成功')
  await fetchData()
}

const handleSave = async () => {
  saving.value = true
  // [MR-SAVE] 入口调试日志（默认关闭）
  debugLog('[MR-SAVE] handleSave 被调用, templateItems.length=', templateItems.value.length, 'itemValues=', JSON.stringify(itemValues.value))
  try {
    const itemList = buildItemList()
    if (itemList === null) return
    // [MR-SAVE] 调试日志：itemList 为 0 说明所有项被跳过（无 id 或校验未过）
    debugLog('[MR-SAVE] itemList 构建完成 length=', itemList.length, JSON.stringify(itemList))
    if (itemList.length === 0) {
      Snackbar.warning('没有可保存的记账项')
      return
    }

    // MR-05：先做异常校验，有疑似输错时弹确认，确认后不重复构建直接保存
    const anomalies = collectAmountAnomalies()
    if (anomalies.length > 0) {
      amountAnomalies.value = anomalies
      pendingItemList.value = itemList
      showAnomalyConfirm.value = true
      return
    }

    await persistItemList(itemList)
  } catch (e) {
    // [MR-SAVE] 关键：此前这里把所有异常静默吞掉（「拦截器已处理」），现在打到控制台定位问题
    console.error('[MR-SAVE] 保存流程抛出异常（此前被静默吞掉）:', e)
  } finally {
    saving.value = false
  }
}

/** 用户在异常确认框点「确认无误」后继续保存。 */
const confirmAmountAnomalies = async () => {
  showAnomalyConfirm.value = false
  const itemList = pendingItemList.value
  pendingItemList.value = null
  if (!itemList) return
  saving.value = true
  try {
    await persistItemList(itemList)
  } catch (e) {
    console.error('[MR-SAVE] 异常确认后保存失败:', e)
  } finally {
    saving.value = false
  }
}

/** 用户点「返回修改」：关闭弹窗并放弃本次待提交列表。 */
const cancelAmountAnomalies = () => {
  showAnomalyConfirm.value = false
  pendingItemList.value = null
}

</script>

<template>
  <div class="record-page">
    <!-- 顶部导航（I11 + Q1：统一用 PageHeader，含历史栈兜底） -->
    <PageHeader :title="bookName" show-back show-money-toggle />

    <!-- 年月选择 -->
    <div class="month-selector" @click="openMonthPicker">
      <span class="month-text">{{ monthLabel }}</span>
      <AppIcon name="chevron-down" :size="16" :stroke-width="2.2" />
    </div>

    <div class="page-body">
      <!-- 加载 / 空状态 -->
      <StateView
        v-if="loading || templateItems.length === 0"
        :state="loading ? 'loading' : 'empty'"
        empty-text="还没有记账项"
        empty-sub="请先编辑账目模板"
        empty-icon="notebook-text"
      />

      <!-- 记账表单 -->
      <template v-else>
        <!-- MR-01：本月为空时沿用上月余额的提示条 -->
        <div v-if="carriedOver" class="carry-banner">
          <span class="carry-text">已沿用 {{ carriedOverLabel }} 的余额，请确认本月变动项</span>
          <button class="carry-clear" type="button" @click="clearCarriedOver">清空重填</button>
        </div>

        <!-- 实时汇总卡片 -->
        <div class="summary-card">
          <div class="summary-item">
            <span class="summary-label">总资产</span>
            <MoneyText :value="totalAsset" size="md" />
          </div>
          <div class="summary-divider"></div>
          <div class="summary-item">
            <span class="summary-label">总负债</span>
            <MoneyText :value="totalLiability" size="md" />
          </div>
          <div class="summary-divider"></div>
          <div class="summary-item">
            <span class="summary-label">净资产</span>
            <MoneyText :value="netAsset" size="md" />
          </div>
        </div>

        <!-- 资产项 -->
        <div v-if="assetItems.length > 0" class="item-group">
          <div class="group-header">
            <span class="group-dot asset-dot"></span>
            <span class="group-label">资产</span>
          </div>
          <div class="item-list">
            <div v-for="item in assetItems" :key="item.id" class="item-row">
              <div class="item-info">
                <svg v-if="item.icon" class="item-icon"><use :href="`${iconsUrl}#icon-${item.icon}`"/></svg>
                <span v-else class="item-icon-placeholder">¥</span>
                <span class="item-name">{{ item.itemName }}</span>
              </div>
              <div class="item-input-wrapper">
                <input
                  type="number"
                  inputmode="decimal"
                  min="0"
                  class="item-input"
                  :class="{ 'item-input--masked': isAmountMasked(item.id) }"
                  placeholder="0.00"
                  v-model="itemValues[item.id!]"
                  @focus="focusedAmountId = item.id!"
                  @blur="focusedAmountId = null"
                />
                <span v-if="isAmountMasked(item.id)" class="item-mask" aria-hidden="true">••••</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 负债项 -->
        <div v-if="liabilityItems.length > 0" class="item-group">
          <div class="group-header">
            <span class="group-dot liability-dot"></span>
            <span class="group-label">负债</span>
          </div>
          <div class="item-list">
            <div v-for="item in liabilityItems" :key="item.id" class="item-row">
              <div class="item-info">
                <svg v-if="item.icon" class="item-icon"><use :href="`${iconsUrl}#icon-${item.icon}`"/></svg>
                <span v-else class="item-icon-placeholder">¥</span>
                <span class="item-name">{{ item.itemName }}</span>
              </div>
              <div class="item-input-wrapper">
                <input
                  type="number"
                  inputmode="decimal"
                  min="0"
                  class="item-input"
                  :class="{ 'item-input--masked': isAmountMasked(item.id) }"
                  placeholder="0.00"
                  v-model="itemValues[item.id!]"
                  @focus="focusedAmountId = item.id!"
                  @blur="focusedAmountId = null"
                />
                <span v-if="isAmountMasked(item.id)" class="item-mask" aria-hidden="true">••••</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 不统计项 -->
        <div v-if="ignoreItems.length > 0" class="item-group">
          <div class="group-header">
            <span class="group-dot ignore-dot"></span>
            <span class="group-label">仅记录</span>
          </div>
          <div class="item-list">
            <div v-for="item in ignoreItems" :key="item.id" class="item-row">
              <div class="item-info">
                <svg v-if="item.icon" class="item-icon"><use :href="`${iconsUrl}#icon-${item.icon}`"/></svg>
                <span v-else class="item-icon-placeholder">¥</span>
                <span class="item-name">{{ item.itemName }}</span>
              </div>
              <div class="item-input-wrapper">
                <input
                  type="number"
                  inputmode="decimal"
                  min="0"
                  class="item-input"
                  :class="{ 'item-input--masked': isAmountMasked(item.id) }"
                  placeholder="0.00"
                  v-model="itemValues[item.id!]"
                  @focus="focusedAmountId = item.id!"
                  @blur="focusedAmountId = null"
                />
                <span v-if="isAmountMasked(item.id)" class="item-mask" aria-hidden="true">••••</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 环比 / 同比对比卡片 -->
        <div class="compare-card">
          <div class="compare-row">
            <div class="compare-label">
              <span class="compare-name">环比</span>
              <span class="compare-sub">较上月</span>
            </div>
            <div class="compare-values">
              <span class="compare-amount" :style="{ color: getChangeColor(momAmount) }">{{ momText }}</span>
              <span class="compare-rate" :style="{ color: getChangeColor(momAmount) }">{{ getChangeText(momRate) }}</span>
            </div>
          </div>
          <div class="compare-divider"></div>
          <div class="compare-row">
            <div class="compare-label">
              <span class="compare-name">同比</span>
              <span class="compare-sub">较去年同月</span>
            </div>
            <div class="compare-values">
              <span class="compare-amount" :style="{ color: getChangeColor(yoyAmount) }">{{ yoyText }}</span>
              <span class="compare-rate" :style="{ color: getChangeColor(yoyAmount) }">{{ getChangeText(yoyRate) }}</span>
            </div>
          </div>
        </div>

        <!-- 本月备注 -->
        <div class="note-card">
          <div class="note-header">
            <AppIcon name="file-text" :size="16" class="note-icon" />
            <span class="note-title">本月备注</span>
          </div>
          <textarea
            class="note-textarea"
            v-model="note"
            rows="3"
            maxlength="200"
            :placeholder="noteHint"
          ></textarea>
          <div class="note-foot">
            <span class="note-count">{{ note.length }}/200</span>
          </div>
        </div>
      </template>
    </div>

    <!-- 底部保存按钮 -->
    <div v-if="templateItems.length > 0" class="bottom-action">
      <button class="save-btn" :disabled="saving" @click="handleSave">
        {{ saving ? '保存中...' : '保存' }}
      </button>
    </div>

    <!-- 年月选择弹窗 -->
    <var-popup v-model:show="showMonthPicker" position="bottom" round>
      <div class="month-picker">
        <div class="picker-header">
          <button class="picker-cancel" @click="showMonthPicker = false">取消</button>
          <span class="picker-title">选择月份</span>
          <button class="picker-confirm" @click="confirmMonthPick">确定</button>
        </div>
        <div class="picker-body">
          <div class="picker-column">
            <div
              v-for="y in yearOptions"
              :key="y"
              class="picker-option"
              :class="{ active: pickerYear === y }"
              @click="pickerYear = y"
            >
              {{ y }}年
            </div>
          </div>
          <div class="picker-column">
            <div
              v-for="m in monthOptions"
              :key="m"
              class="picker-option"
              :class="{ active: pickerMonth === m }"
              @click="pickerMonth = m"
            >
              {{ m }}月
            </div>
          </div>
        </div>
      </div>
    </var-popup>

    <!-- MR-05：金额异常确认 -->
    <var-dialog
      v-model:show="showAnomalyConfirm"
      title="金额波动较大"
      confirm-button-text="确认无误，继续保存"
      cancel-button-text="返回修改"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--brand)"
      @confirm="confirmAmountAnomalies"
      @cancel="cancelAmountAnomalies"
    >
      <div class="anomaly-tips">以下账户与上月相比波动较大，请确认是否输错：</div>
      <div class="anomaly-list">
        <div v-for="a in amountAnomalies" :key="a.name" class="anomaly-row">
          <div class="anomaly-name">{{ a.name }}</div>
          <div class="anomaly-values">
            <span>上月 {{ displayMoney(a.prev) }}</span>
            <span>本月 {{ displayMoney(a.current) }}</span>
            <span class="anomaly-diff">差额 {{ a.diff > 0 ? '+' : '' }}{{ displayMoney(a.diff) }}</span>
          </div>
        </div>
      </div>
    </var-dialog>

    <!-- I6：切换月份前确认（有未保存修改时） -->
    <var-dialog
      v-model:show="showSwitchConfirm"
      title="切换月份"
      confirm-button-text="放弃修改并切换"
      cancel-button-text="继续编辑"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--semantic-danger)"
      @confirm="confirmSwitchMonth"
    >
      <div class="switch-confirm-tips">
        当前月份有未保存的修改，切换后将丢失。确定要放弃修改并切换到 {{ pendingYear }} 年 {{ pendingMonth }} 月吗？
      </div>
    </var-dialog>
  </div>
</template>

<style scoped>
.record-page {
  min-height: 100vh;
  background: var(--bg-canvas);
  display: flex;
  flex-direction: column;
}

/* I6：切换月份确认弹窗 */
.switch-confirm-tips {
  font-size: var(--text-body);
  color: var(--text-secondary);
  line-height: 1.8;
}

/* MR-05：金额异常确认弹窗 */
.anomaly-tips {
  font-size: var(--text-body);
  color: var(--text-secondary);
  line-height: 1.8;
  margin-bottom: var(--space-3);
}
.anomaly-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  max-height: 45vh;
  overflow-y: auto;
}
.anomaly-row {
  background: var(--bg-canvas);
  border-radius: var(--radius-sm);
  padding: var(--space-2) var(--space-3);
}
.anomaly-name {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
  margin-bottom: 2px;
}
.anomaly-values {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  font-size: var(--text-caption);
  color: var(--text-secondary);
}
.anomaly-diff {
  color: var(--semantic-danger);
}

/* 年月选择 */
.month-selector {
  background: var(--bg-surface);
  padding: var(--space-2) var(--space-4);
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-1);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  border-bottom: 1px solid var(--separator);
}
.month-text {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--brand);
}
.month-selector :deep(svg) {
  color: var(--brand);
  transition: transform var(--duration-fast) var(--ease-out);
}

/* 页面主体 */
.page-body {
  flex: 1;
  padding: var(--space-3) var(--page-padding) 0;
  padding-bottom: calc(24px + env(safe-area-inset-bottom, 0px));
}

/* MR-01：沿用上月余额提示条 */
.carry-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  background: var(--bg-surface);
  border-left: 3px solid var(--brand);
  border-radius: var(--radius-md);
  padding: var(--space-2) var(--space-3);
  margin-bottom: var(--space-3);
  box-shadow: var(--shadow-xs);
}
.carry-text {
  font-size: var(--text-sm);
  color: var(--text-secondary);
  line-height: 1.5;
}
.carry-clear {
  flex-shrink: 0;
  border: none;
  background: none;
  padding: 0;
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  color: var(--brand);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}

/* 汇总卡片 */
.summary-card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-4) var(--space-5);
  display: flex;
  align-items: center;
  box-shadow: var(--shadow-sm);
  margin-bottom: var(--space-5);
}
.summary-item {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.summary-label {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.summary-divider {
  width: 1px;
  height: 28px;
  background: var(--separator);
}

/* 环比 / 同比对比卡片 */
.compare-card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-3) var(--space-4);
  box-shadow: var(--shadow-sm);
  margin-bottom: var(--space-2);
}
.compare-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-1) 0;
}
.compare-divider {
  height: 1px;
  background: var(--separator);
  margin: 2px 0;
}
.compare-label {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}
.compare-name {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}
.compare-sub {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.compare-values {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}
.compare-amount {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
}
.compare-rate {
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  min-width: 56px;
  text-align: right;
}

/* 本月备注 */
.note-card {
  background: var(--bg-surface);
  border-radius: var(--radius-lg);
  padding: var(--space-3) var(--space-4);
  box-shadow: var(--shadow-sm);
  margin-bottom: var(--space-2);
}
.note-header {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}
.note-icon {
  color: var(--brand);
  flex-shrink: 0;
}
.note-title {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}
.note-textarea {
  width: 100%;
  border: 1.5px solid var(--separator);
  border-radius: var(--radius-md);
  padding: var(--space-2) var(--space-3);
  font-size: var(--text-body);
  line-height: 1.6;
  color: var(--text-primary);
  background: var(--bg-surface-2);
  resize: none;
  font-family: inherit;
  transition: border-color var(--duration-fast), background-color var(--duration-fast);
  box-sizing: border-box;
}
.note-textarea:focus {
  outline: none;
  border-color: var(--brand);
  background: var(--bg-surface);
}
.note-textarea::placeholder {
  color: var(--text-quaternary);
  font-size: var(--text-sm);
}
.note-foot {
  display: flex;
  justify-content: flex-end;
  margin-top: var(--space-1);
}
.note-count {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

/* 分组 */
.item-group {
  margin-bottom: var(--space-5);
}
.group-header {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
  padding-left: var(--space-1);
}
.group-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
.asset-dot { background: var(--semantic-down); }
.liability-dot { background: var(--semantic-up); }
.ignore-dot { background: var(--text-tertiary); }
.group-label {
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}

/* 记账项列表 */
.item-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.item-row {
  background: var(--bg-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3) var(--space-4);
  display: flex;
  align-items: center;
  justify-content: space-between;
  box-shadow: var(--shadow-xs);
}
.item-info {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}
.item-icon {
  width: 22px;
  height: 22px;
  flex-shrink: 0;
  color: var(--brand);
}
.item-icon-placeholder {
  width: 22px;
  height: 22px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-body);
  color: var(--brand);
  flex-shrink: 0;
}
.item-name {
  font-size: var(--text-body);
  color: var(--text-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item-input-wrapper {
  position: relative;
  flex-shrink: 0;
  margin-left: var(--space-3);
}

/* 隐私模式：输入框内的真实金额不透明度置零，用固定四点盖住，
   聚焦时由 focusedAmountId 解除，避免从点数反推金额位数 */
.item-input--masked {
  color: transparent;
  caret-color: transparent;
}
.item-input--masked::placeholder {
  color: transparent;
}
.item-mask {
  position: absolute;
  top: 0;
  right: var(--space-2);
  bottom: 0;
  display: flex;
  align-items: center;
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  letter-spacing: 1px;
  color: var(--text-primary);
  pointer-events: none;
}
.item-input {
  width: 100px;
  height: 36px;
  border: 1.5px solid var(--separator);
  border-radius: var(--radius-sm);
  padding: 0 var(--space-2);
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  color: var(--text-primary);
  text-align: right;
  background: var(--bg-surface-2);
  transition: border-color var(--duration-fast), background-color var(--duration-fast);
  -webkit-appearance: none;
}
.item-input:focus {
  outline: none;
  border-color: var(--brand);
  background: var(--bg-surface);
}
.item-input::placeholder {
  color: var(--text-quaternary);
  font-weight: var(--weight-regular);
}
/* 隐藏数字输入的上下箭头 */
.item-input::-webkit-inner-spin-button,
.item-input::-webkit-outer-spin-button {
  -webkit-appearance: none;
  margin: 0;
}
.item-input[type=number] {
  -moz-appearance: textfield;
}

/* 底部保存按钮 */
.bottom-action {
  position: fixed;
  bottom: 0;
  left: 0;
  right: 0;
  padding: var(--space-3) var(--page-padding);
  padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px));
  background: linear-gradient(to top, var(--bg-canvas) 60%, transparent);
  z-index: 10;
}
.save-btn {
  width: 100%;
  height: 48px;
  border: none;
  border-radius: var(--radius-lg);
  background: linear-gradient(135deg, var(--brand) 0%, var(--brand-accent) 100%);
  color: #fff;
  font-size: var(--text-body);
  font-weight: var(--weight-semibold);
  letter-spacing: 0.5px;
  cursor: pointer;
  box-shadow: 0 4px 16px rgba(255, 85, 0, 0.35);
  transition: transform var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast);
  -webkit-tap-highlight-color: transparent;
}
.save-btn:active {
  transform: scale(0.97);
  box-shadow: 0 2px 8px rgba(255, 85, 0, 0.25);
}
.save-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

/* 年月选择弹窗 */
.month-picker {
  background: var(--bg-surface);
  border-radius: var(--radius-lg) var(--radius-lg) 0 0;
  padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px));
}
.picker-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-4) var(--space-4);
  border-bottom: 1px solid var(--separator);
}
.picker-cancel {
  font-size: var(--text-body);
  color: var(--text-secondary);
  background: none;
  border: none;
  cursor: pointer;
}
.picker-title {
  font-size: var(--text-title-3);
  font-weight: var(--weight-semibold);
  color: var(--text-primary);
}
.picker-confirm {
  font-size: var(--text-body);
  color: var(--brand);
  font-weight: var(--weight-semibold);
  background: none;
  border: none;
  cursor: pointer;
}
.picker-body {
  display: flex;
  height: 240px;
}
.picker-column {
  flex: 1;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
}
.picker-option {
  padding: var(--space-2) 0;
  text-align: center;
  font-size: var(--text-body);
  color: var(--text-secondary);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  transition: all var(--duration-fast);
}
.picker-option.active {
  color: var(--brand);
  font-weight: var(--weight-bold);
  background: var(--brand-soft);
}
</style>
