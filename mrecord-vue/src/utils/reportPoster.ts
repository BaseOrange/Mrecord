import QRCode from 'qrcode'
import type { AnnualReport } from '@/api/modules/book'
import { formatMoney } from '@/utils/format'

/**
 * 年度报告长图生成器。
 *
 * 为什么用 Canvas 而不是 html2canvas：
 * - 不引入 HTML 截图的兼容坑（字体、阴影、跨域图片），代码量与产物都可控；
 * - 输出固定 750px 宽的 2x 图，微信/相册保存后清晰。
 *
 * 图内包含站点二维码，扫码打开 /report?year=YYYY 的在线版本。
 */

const WIDTH = 750
const PADDING = 40

const FONT_FAMILY =
  '-apple-system, BlinkMacSystemFont, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif'

const COLORS = {
  page: '#F5F6F8',
  card: '#FFFFFF',
  text: '#1C1C1E',
  secondary: '#6B6B70',
  tertiary: '#9A9AA0',
  separator: '#ECECEF',
  brand: '#FF6500',
  brandSoft: 'rgba(255, 101, 0, 0.10)',
  up: '#E5484D',
  down: '#1F9D55',
}

const FONT = {
  hero: `700 64px ${FONT_FAMILY}`,
  year: `700 112px ${FONT_FAMILY}`,
  title: `700 34px ${FONT_FAMILY}`,
  section: `700 26px ${FONT_FAMILY}`,
  body: `400 24px ${FONT_FAMILY}`,
  small: `400 20px ${FONT_FAMILY}`,
  number: `600 30px ${FONT_FAMILY}`,
  numberLg: `700 40px ${FONT_FAMILY}`,
}

/** 金额轴缩写：1.2万 / 3,456 */
const compactMoney = (value: number): string => {
  const abs = Math.abs(value)
  if (abs >= 100_000_000) return `${(value / 100_000_000).toFixed(1)}亿`
  if (abs >= 10_000) return `${(value / 10_000).toFixed(1)}万`
  return Math.round(value).toLocaleString('zh-CN')
}

const changeText = (change: number, rate?: number | null): string => {
  const sign = change > 0 ? '+' : change < 0 ? '-' : ''
  const amount = `${sign}¥${formatMoney(Math.abs(change))}`
  if (rate === undefined || rate === null) return amount
  const rateSign = rate > 0 ? '+' : ''
  return `${amount}（${rateSign}${rate.toFixed(2)}%）`
}

/** 按宽度折行，最多 maxLines 行，超出补省略号 */
const wrapLines = (
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number,
  maxLines: number,
): string[] => {
  const lines: string[] = []
  let current = ''
  for (const char of text) {
    const next = current + char
    if (ctx.measureText(next).width > maxWidth && current) {
      lines.push(current)
      current = char
      if (lines.length >= maxLines) { current = ''; break }
    } else {
      current = next
    }
  }
  if (current) lines.push(current)
  if (lines.length === maxLines && text.length > lines.join('').length) {
    lines[lines.length - 1] = `${lines[lines.length - 1].slice(0, -1)}…`
  }
  return lines.slice(0, maxLines)
}

/** 圆角矩形路径 */
const roundRect = (ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) => {
  ctx.beginPath()
  ctx.moveTo(x + r, y)
  ctx.arcTo(x + w, y, x + w, y + h, r)
  ctx.arcTo(x + w, y + h, x, y + h, r)
  ctx.arcTo(x, y + h, x, y, r)
  ctx.arcTo(x, y, x + w, y, r)
  ctx.closePath()
}

const loadImage = (src: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = reject
    image.src = src
  })

/** 净资产折线（12 个月，缺月断线） */
const drawNetAssetChart = (ctx: CanvasRenderingContext2D, report: AnnualReport, top: number) => {
  const left = PADDING + 92
  const right = WIDTH - PADDING - 24
  const height = 210
  const chartTop = top + 40
  const chartBottom = chartTop + height

  const values = report.months.map(point => point.netAsset)
  if (!values.length) return top
  const min = Math.min(...values)
  const max = Math.max(...values)
  const span = max - min || 1
  const pad = span * 0.18
  const low = min - pad
  const high = max + pad

  const xFor = (month: number) => left + ((month - 1) / 11) * (right - left)
  const yFor = (value: number) => chartBottom - ((value - low) / (high - low)) * height

  // 网格 + 金额刻度
  ctx.textAlign = 'right'
  ctx.font = FONT.small
  ctx.fillStyle = COLORS.tertiary
  for (let i = 0; i <= 2; i++) {
    const ratio = i / 2
    const y = chartBottom - ratio * height
    ctx.strokeStyle = COLORS.separator
    ctx.lineWidth = 1
    ctx.beginPath()
    ctx.moveTo(left, y)
    ctx.lineTo(right, y)
    ctx.stroke()
    ctx.fillText(compactMoney(low + ratio * (high - low)), left - 10, y + 7)
  }

  // 月份轴（每 3 个月标一次）
  ctx.textAlign = 'center'
  for (let month = 1; month <= 12; month += 1) {
    if (month % 3 !== 0 && month !== 1) continue
    ctx.fillStyle = COLORS.tertiary
    ctx.fillText(`${month}月`, xFor(month), chartBottom + 30)
  }

  // 折线分段：缺失月份断开
  const points = report.months
    .slice()
    .sort((a, b) => a.month - b.month)
    .map(point => ({ x: xFor(point.month), y: yFor(point.netAsset) }))

  ctx.strokeStyle = COLORS.brand
  ctx.lineWidth = 4
  ctx.lineJoin = 'round'
  ctx.lineCap = 'round'
  ctx.beginPath()
  let started = false
  let previousMonth = 0
  for (const point of points) {
    const month = report.months.find(p => xFor(p.month) === point.x)?.month ?? 0
    const contiguous = started && month === previousMonth + 1
    if (!started || !contiguous) ctx.moveTo(point.x, point.y)
    else ctx.lineTo(point.x, point.y)
    started = true
    previousMonth = month
  }
  ctx.stroke()

  // 端点
  for (const point of points) {
    ctx.beginPath()
    ctx.arc(point.x, point.y, 4, 0, Math.PI * 2)
    ctx.fillStyle = COLORS.brand
    ctx.fill()
    ctx.strokeStyle = '#fff'
    ctx.lineWidth = 2
    ctx.stroke()
  }

  ctx.textAlign = 'left'
  return chartBottom + 46
}

/** 生成 750 逻辑宽度的年度报告长图，返回 PNG dataURL */
export const createAnnualReportPoster = async (
  report: AnnualReport,
  targetUrl: string,
): Promise<string> => {
  const scale = 2
  const canvas = document.createElement('canvas')
  const measure = canvas.getContext('2d')
  if (!measure) throw new Error('当前浏览器不支持 Canvas')

  // 先生成隐藏上下文量出备注行数
  measure.font = FONT.body
  const contentWidth = WIDTH - PADDING * 2 - 120
  const noteLines = report.notes.slice(0, 6).flatMap(note =>
    wrapLines(measure, `${note.bookName}：${note.note}`, contentWidth, 2),
  )
  const bookCount = Math.min(report.books.length, 5)

  const posterHeight =
    210 + // 头部 + 年份
    250 + // 净资产 hero
    150 + // 资产/负债双卡
    316 + // 曲线
    180 + // 最佳/最差
    (noteLines.length ? 90 + noteLines.length * 36 : 0) +
    (bookCount ? 70 + bookCount * 66 : 0) +
    330 // 二维码 + 页脚

  canvas.width = WIDTH * scale
  canvas.height = posterHeight * scale
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('当前浏览器不支持 Canvas')
  ctx.scale(scale, scale)

  // 背景
  ctx.fillStyle = COLORS.page
  ctx.fillRect(0, 0, WIDTH, posterHeight)

  // ===== 头部 =====
  let y = 64
  ctx.fillStyle = COLORS.brand
  ctx.beginPath()
  ctx.arc(PADDING + 14, y + 14, 14, 0, Math.PI * 2)
  ctx.fill()
  ctx.fillStyle = COLORS.text
  ctx.font = FONT.title
  ctx.textAlign = 'left'
  ctx.fillText('月衡', PADDING + 40, y + 24)
  ctx.fillStyle = COLORS.tertiary
  ctx.font = FONT.small
  ctx.fillText('Mrecord', PADDING + 40 + ctx.measureText('月衡').width + 60, y + 22)
  ctx.textAlign = 'right'
  ctx.fillStyle = COLORS.secondary
  ctx.font = FONT.small
  ctx.fillText('年度财务报告', WIDTH - PADDING, y + 22)

  // 年份
  y += 60
  ctx.textAlign = 'left'
  ctx.fillStyle = COLORS.text
  ctx.font = FONT.year
  ctx.fillText(String(report.year), PADDING, y + 108)
  ctx.fillStyle = COLORS.secondary
  ctx.font = FONT.body
  ctx.fillText(
    `${report.bookCount} 本账簿 · ${report.recordedMonths} 个月记录`,
    PADDING,
    y + 152,
  )

  // ===== 年末净资产 =====
  y += 210
  const heroHeight = 210
  ctx.fillStyle = COLORS.card
  roundRect(ctx, PADDING, y, WIDTH - PADDING * 2, heroHeight, 24)
  ctx.fill()

  ctx.textAlign = 'left'
  ctx.fillStyle = COLORS.secondary
  ctx.font = FONT.body
  ctx.fillText('年末净资产', PADDING + 28, y + 46)

  ctx.fillStyle = COLORS.text
  ctx.font = FONT.hero
  ctx.fillText(`¥${formatMoney(report.netAssetEnd)}`, PADDING + 28, y + 116)

  ctx.font = FONT.small
  ctx.fillStyle = COLORS.tertiary
  ctx.fillText('较年初', PADDING + 28, y + 166)
  const changeLabelWidth = ctx.measureText('较年初').width
  ctx.font = FONT.number
  ctx.fillStyle = report.netAssetChange >= 0 ? COLORS.up : COLORS.down
  ctx.fillText(
    changeText(report.netAssetChange, report.netAssetChangeRate),
    PADDING + 28 + changeLabelWidth + 10,
    y + 166,
  )

  // ===== 资产 / 负债 =====
  y += heroHeight + 20
  const halfWidth = (WIDTH - PADDING * 2 - 20) / 2
  const gridHeight = 120
  const cards = [
    { label: '年末总资产', value: report.totalAssetEnd, color: '#34C759' },
    { label: '年末总负债', value: report.totalLiabilityEnd, color: '#FF3B30' },
  ]
  cards.forEach((card, index) => {
    const x = PADDING + index * (halfWidth + 20)
    ctx.fillStyle = COLORS.card
    roundRect(ctx, x, y, halfWidth, gridHeight, 20)
    ctx.fill()
    ctx.fillStyle = card.color
    ctx.beginPath()
    ctx.arc(x + 24, y + 32, 5, 0, Math.PI * 2)
    ctx.fill()
    ctx.fillStyle = COLORS.tertiary
    ctx.font = FONT.small
    ctx.fillText(card.label, x + 38, y + 38)
    ctx.fillStyle = COLORS.text
    ctx.font = FONT.numberLg
    ctx.fillText(`¥${formatMoney(card.value)}`, x + 24, y + 88)
  })

  // ===== 净资产走势 =====
  y += gridHeight + 30
  ctx.fillStyle = COLORS.text
  ctx.font = FONT.section
  ctx.textAlign = 'left'
  ctx.fillText('净资产走势', PADDING + 4, y + 28)
  y += 8
  y = drawNetAssetChart(ctx, report, y)

  // ===== 高光 =====
  y += 6
  const bestLabel =
    report.bestMonth && report.bestMonth.netAssetChange < 0 ? '回落最少' : '增长最多'
  const worstLabel =
    report.worstMonth && report.worstMonth.netAssetChange >= 0 ? '增幅最小' : '回落最多'
  const highlights = [
    { label: bestLabel, point: report.bestMonth },
    { label: worstLabel, point: report.worstMonth },
  ]
  highlights.forEach((item, index) => {
    const x = PADDING + index * (halfWidth + 20)
    ctx.textAlign = 'left'
    ctx.fillStyle = COLORS.card
    roundRect(ctx, x, y, halfWidth, 130, 20)
    ctx.fill()
    ctx.fillStyle = COLORS.tertiary
    ctx.font = FONT.small
    ctx.fillText(item.label, x + 24, y + 34)
    ctx.fillStyle = COLORS.text
    ctx.font = FONT.number
    ctx.fillText(item.point ? `${item.point.month} 月` : '—', x + 24, y + 74)
    if (item.point) {
      ctx.fillStyle = item.point.netAssetChange >= 0 ? COLORS.up : COLORS.down
      ctx.font = FONT.small
      ctx.fillText(changeText(item.point.netAssetChange, item.point.changeRate), x + 24, y + 108)
    }
  })
  y += 150

  // ===== 备注 =====
  if (noteLines.length) {
    ctx.fillStyle = COLORS.text
    ctx.font = FONT.section
    ctx.textAlign = 'left'
    ctx.fillText('年度备注', PADDING + 4, y + 26)
    y += 44
    ctx.fillStyle = COLORS.card
    roundRect(ctx, PADDING, y, WIDTH - PADDING * 2, noteLines.length * 36 + 32, 20)
    ctx.fill()
    ctx.font = FONT.body
    noteLines.forEach((line, index) => {
      ctx.fillStyle = index === 0 ? COLORS.text : COLORS.secondary
      ctx.fillText(line, PADDING + 24, y + 42 + index * 36)
    })
    y += noteLines.length * 36 + 52
  }

  // ===== 账簿拆分 =====
  if (bookCount) {
    ctx.fillStyle = COLORS.text
    ctx.font = FONT.section
    ctx.textAlign = 'left'
    ctx.fillText('账簿拆分', PADDING + 4, y + 26)
    y += 44
    ctx.fillStyle = COLORS.card
    roundRect(ctx, PADDING, y, WIDTH - PADDING * 2, bookCount * 66 + 20, 20)
    ctx.fill()
    report.books.slice(0, bookCount).forEach((book, index) => {
      const rowY = y + 46 + index * 66
      ctx.fillStyle = COLORS.text
      ctx.font = FONT.body
      ctx.textAlign = 'left'
      ctx.fillText(book.bookName, PADDING + 24, rowY)
      ctx.fillStyle = COLORS.secondary
      ctx.font = FONT.small
      ctx.fillText(`记录 ${book.recordedMonths} 个月`, PADDING + 24, rowY + 26)
      ctx.textAlign = 'right'
      ctx.fillStyle = COLORS.text
      ctx.font = FONT.number
      ctx.fillText(`¥${formatMoney(book.netAssetEnd)}`, WIDTH - PADDING - 24, rowY + 8)
      ctx.textAlign = 'left'
    })
    y += bookCount * 66 + 40
  }

  // ===== 二维码 + 页脚 =====
  const qrSize = 148
  const qrX = WIDTH - PADDING - qrSize - 24
  const qrY = posterHeight - qrSize - 96
  ctx.fillStyle = '#FFFFFF'
  roundRect(ctx, qrX - 12, qrY - 12, qrSize + 24, qrSize + 24, 16)
  ctx.fill()

  try {
    const qrDataUrl = await QRCode.toDataURL(targetUrl, {
      width: qrSize * scale,
      margin: 1,
      color: { dark: '#1C1C1E', light: '#FFFFFF' },
    })
    const image = await loadImage(qrDataUrl)
    ctx.drawImage(image, qrX, qrY, qrSize, qrSize)
  } catch {
    ctx.fillStyle = COLORS.tertiary
    ctx.font = FONT.small
    ctx.textAlign = 'center'
    ctx.fillText('二维码生成失败', qrX + qrSize / 2, qrY + qrSize / 2)
  }

  ctx.textAlign = 'left'
  ctx.fillStyle = COLORS.text
  ctx.font = FONT.body
  ctx.fillText('扫码查看完整报告', PADDING + 4, qrY + 48)
  ctx.fillStyle = COLORS.secondary
  ctx.font = FONT.small
  ctx.fillText(`${report.year} 年度总结 · 含交互图表与明细`, PADDING + 4, qrY + 82)

  ctx.fillStyle = COLORS.tertiary
  ctx.font = FONT.small
  ctx.fillText(`月衡 Mrecord · ${new Date().toLocaleDateString('zh-CN')}`, PADDING + 4, posterHeight - 44)

  return canvas.toDataURL('image/png')
}
