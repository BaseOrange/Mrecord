/**
 * 历史数据导入的 CSV 解析与预校验（MR-08）。
 *
 * 约定使用长表：year, month, item_name, value（必填），note（可选）。
 * 同时兼容中文表头（年份/月份/账户/金额/备注）。解析只负责结构与格式，
 * 账户到模板项的映射由页面完成，最终写入仍由后端事务校验。
 */

/** 解析后的单行数据 */
export interface ParsedImportRow {
  /** CSV 中的行号（从 1 开始，含表头） */
  line: number
  year: number
  month: number
  sourceName: string
  value: number
  note: string
}

/** 解析/校验问题 */
export interface ParseIssue {
  line: number
  message: string
}

/** 解析结果 */
export interface ParsedImportCsv {
  rows: ParsedImportRow[]
  issues: ParseIssue[]
  /** 去重后的账户名（保持首次出现顺序） */
  itemNames: string[]
  /** 数据覆盖到的月份（yyyy-MM，升序） */
  months: string[]
  /** 首尾月份之间缺失的月份（yyyy-MM） */
  missingMonths: string[]
}

interface CsvRecord {
  line: number
  fields: string[]
}

/** 解析 CSV 文本为记录列表，支持双引号、转义双引号、CRLF 与字段内换行。 */
function parseCsvRecords(text: string): CsvRecord[] {
  const source = text.replace(/^\uFEFF/, '')
  const records: CsvRecord[] = []
  let fields: string[] = []
  let field = ''
  let inQuotes = false
  let line = 1
  let recordLine = 1

  const pushField = () => {
    fields.push(field)
    field = ''
  }
  const pushRecord = () => {
    pushField()
    records.push({ line: recordLine, fields })
    fields = []
    recordLine = line
  }

  for (let i = 0; i < source.length; i++) {
    const ch = source[i]
    if (inQuotes) {
      if (ch === '"') {
        if (source[i + 1] === '"') {
          field += '"'
          i++
        } else {
          inQuotes = false
        }
      } else {
        if (ch === '\n') line++
        field += ch
      }
      continue
    }

    if (ch === '"') {
      inQuotes = true
    } else if (ch === ',') {
      pushField()
    } else if (ch === '\n') {
      pushRecord()
      line++
      recordLine = line
    } else if (ch === '\r') {
      // CRLF 的 \r 忽略；字段内的 \r 由引号分支保留
    } else {
      field += ch
    }
  }

  // 最后一行没有换行符时补一条记录；纯空白结尾不产生空记录
  if (field.length > 0 || fields.length > 0) {
    pushRecord()
  }
  return records
}

/** 表头别名，全部小写比较。 */
const HEADER_ALIASES: Record<keyof HeaderIndex, string[]> = {
  year: ['year', '年份', '年'],
  month: ['month', '月份', '月'],
  itemName: ['item_name', 'itemname', '账户', '账户名', '项目', '名称'],
  value: ['value', '金额', '数值', '余额'],
  note: ['note', '备注', '说明'],
}

interface HeaderIndex {
  year: number
  month: number
  itemName: number
  value: number
  note: number
}

/** 金额清洗：去掉千分位、货币符号与空白，再转数字。 */
export function normalizeImportAmount(raw: string): number {
  const cleaned = raw.trim().replace(/[,\s￥¥$]/g, '')
  if (cleaned === '') return NaN
  return Number(cleaned)
}

/** 可生成模板的最小记账项结构，避免 utils 依赖 API 模块。 */
export interface TemplateItemLike {
  itemName?: string
  sort?: string
  archived?: number
}

/** CSV 字段转义：含逗号、引号或换行时用双引号包裹，内部引号翻倍。 */
function csvField(value: string): string {
  return /[",\r\n]/.test(value) ? `"${value.replace(/"/g, '""')}"` : value
}

/** 从当前月起往前取 count 个完整月份（升序）。 */
function recentCompletedMonths(now: Date, count: number): { year: number; month: number }[] {
  const months: { year: number; month: number }[] = []
  for (let offset = count; offset >= 1; offset--) {
    const date = new Date(now.getFullYear(), now.getMonth() - offset, 1)
    months.push({ year: date.getFullYear(), month: date.getMonth() + 1 })
  }
  return months
}

/**
 * 根据账簿的记账项生成历史导入模板。
 *
 * 每个未归档记账项在最近两个完整月份各占一行，金额与备注留空由用户填写；
 * 已归档项不进入模板（仍可在导入映射中手动选择）。
 */
export function buildImportTemplate(items: TemplateItemLike[], now: Date = new Date()): string {
  const names = items
    .filter((item) => item.archived !== 1)
    .map((item) => ({ name: (item.itemName || '').trim(), sort: Number(item.sort) || 0 }))
    .filter((item) => item.name !== '')
    .sort((a, b) => a.sort - b.sort)
    .map((item) => item.name)

  const lines = ['year,month,item_name,value,note']
  for (const { year, month } of recentCompletedMonths(now, 2)) {
    for (const name of names) {
      lines.push([String(year), String(month), csvField(name), '', ''].join(','))
    }
  }
  return lines.join('\n')
}

/** 月份序号（year*12 + month），用于计算缺失月份。 */
function monthIndex(year: number, month: number): number {
  return year * 12 + (month - 1)
}

function monthLabel(year: number, month: number): string {
  return `${year}-${String(month).padStart(2, '0')}`
}

/** 解析并预校验 CSV。 */
export function parseImportCsv(text: string): ParsedImportCsv {
  const empty: ParsedImportCsv = {
    rows: [],
    issues: [],
    itemNames: [],
    months: [],
    missingMonths: [],
  }
  if (!text.trim()) {
    return { ...empty, issues: [{ line: 1, message: '文件为空' }] }
  }

  const records = parseCsvRecords(text)
  if (records.length === 0) {
    return { ...empty, issues: [{ line: 1, message: '文件为空' }] }
  }

  const rawHeader = records[0].fields.map((h) => h.trim().toLowerCase())
  const header: HeaderIndex = { year: -1, month: -1, itemName: -1, value: -1, note: -1 }
  for (const key of Object.keys(HEADER_ALIASES) as (keyof HeaderIndex)[]) {
    header[key] = rawHeader.findIndex((h) => HEADER_ALIASES[key].includes(h))
  }

  const missingHeader = (['year', 'month', 'itemName', 'value'] as const).filter(
    (key) => header[key] < 0,
  )
  if (missingHeader.length > 0) {
    const labels: Record<string, string> = {
      year: 'year（年份）',
      month: 'month（月份）',
      itemName: 'item_name（账户名）',
      value: 'value（金额）',
    }
    return {
      ...empty,
      issues: [
        {
          line: 1,
          message: `缺少必需列：${missingHeader.map((key) => labels[key]).join('、')}`,
        },
      ],
    }
  }

  const rows: ParsedImportRow[] = []
  const issues: ParseIssue[] = []
  const names: string[] = []
  const seenNames = new Set<string>()
  const seenRows = new Set<string>()
  const monthSet = new Set<number>()

  for (const record of records.slice(1)) {
    const fields = record.fields
    if (fields.every((f) => f.trim() === '')) continue

    const yearRaw = (fields[header.year] ?? '').trim()
    const monthRaw = (fields[header.month] ?? '').trim()
    const sourceName = (fields[header.itemName] ?? '').trim()
    const valueRaw = (fields[header.value] ?? '').trim()
    const note = header.note >= 0 ? (fields[header.note] ?? '').trim() : ''

    const year = Number(yearRaw)
    if (!Number.isInteger(year) || year < 1900 || year > 2100) {
      issues.push({ line: record.line, message: `年份「${yearRaw}」无效（应为 1900-2100）` })
      continue
    }
    const month = Number(monthRaw)
    if (!Number.isInteger(month) || month < 1 || month > 12) {
      issues.push({ line: record.line, message: `月份「${monthRaw}」无效（应为 1-12）` })
      continue
    }
    if (!sourceName) {
      issues.push({ line: record.line, message: '账户名不能为空' })
      continue
    }
    const value = normalizeImportAmount(valueRaw)
    if (!Number.isFinite(value) || value < 0) {
      issues.push({ line: record.line, message: `金额「${valueRaw}」无效（应为非负数）` })
      continue
    }

    const key = `${year}|${month}|${sourceName}`
    if (seenRows.has(key)) {
      issues.push({
        line: record.line,
        message: `${monthLabel(year, month)} 的账户「${sourceName}」重复出现`,
      })
      continue
    }
    seenRows.add(key)
    monthSet.add(monthIndex(year, month))
    if (!seenNames.has(sourceName)) {
      seenNames.add(sourceName)
      names.push(sourceName)
    }
    rows.push({ line: record.line, year, month, sourceName, value, note })
  }

  const sortedMonths = [...monthSet].sort((a, b) => a - b)
  const months = sortedMonths.map((idx) =>
    monthLabel(Math.floor(idx / 12), (idx % 12) + 1),
  )
  const missingMonths: string[] = []
  if (sortedMonths.length > 0) {
    for (let idx = sortedMonths[0]; idx <= sortedMonths[sortedMonths.length - 1]; idx++) {
      if (!monthSet.has(idx)) {
        missingMonths.push(monthLabel(Math.floor(idx / 12), (idx % 12) + 1))
      }
    }
  }

  if (rows.length === 0 && issues.length === 0) {
    issues.push({ line: 2, message: '没有可导入的数据行' })
  }

  return { rows, issues, itemNames: names, months, missingMonths }
}
