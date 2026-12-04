import {post} from '@/utils/request'
import type {BaseEntity, PageParams, PageResult} from '@/api/types'

// ==================== 类型定义 ====================

/** 账簿信息 */
export interface BookInfo extends BaseEntity {
    /** 操作用户ID */
    userId?: string
    /** 账簿名称 */
    bookName?: string
    /** 当前用户对该账簿的角色（MR-06）：owner / editor / viewer */
    role?: 'owner' | 'editor' | 'viewer'
}

/** 账簿统计数据（含审计字段） */
export interface BookStatistics extends BaseEntity {
    /** 账簿ID */
    bookId?: string
    /** 账簿名称 */
    bookName?: string
    /** 所属用户ID */
    userId?: string
    /** 统计年份 */
    year?: number
    /** 统计月份 */
    month?: number
    /** 当月总资产 */
    totalAsset?: number
    /** 当月总负债 */
    totalLiability?: number
    /** 当月净资产 */
    netAsset?: number
    /** 环比增长率（百分比，非金额：如 10.50 表示较上月 +10.50%，负数为下跌；上月净资产为 0 时返回 0） */
    monthOnMonth?: number
    /** 同比增长率（百分比，非金额：如 -5.20 表示较去年同月 -5.20%；去年同月净资产为 0 时返回 0） */
    yearOnYear?: number
    /** 用户本月汇总备注 */
    note?: string
}

/** 创建/更新账簿传参 */
export interface SaveBookParams {
    /** 账簿ID（更新时必传） */
    id?: string
    /** 账簿名称 */
    bookName: string
}

/** 删除账簿传参 */
export interface DeleteBookParams {
    /** 账簿ID */
    id: string
}

/** 账簿列表查询传参 */
export interface ListBooksParams extends PageParams {
    /** 账簿名称 */
    name?: string
}

/** 指定账簿详细统计响应 */
export interface BookDetailedStatistics {
    /** 开始年月 yyyyMM */
    startYearMonth?: string | null
    /** 结束年月 yyyyMM */
    endYearMonth?: string | null
    /** 区间财务汇总数据 */
    recordList?: BookStatistics[]
}

// ==================== 接口方法 ====================

/** 创建账簿 */
export function createBook(data: SaveBookParams) {
    return post<BookInfo>('/book/create', data)
}

/** 更新账簿 */
export function updateBook(data: SaveBookParams) {
    return post<BookInfo>('/book/update', data)
}

/** 删除账簿 */
export function deleteBook(data: DeleteBookParams) {
    return post<void>('/book/delete', data)
}

/** 获取账簿列表 */
export function listBooks(data?: ListBooksParams) {
    return post<PageResult<BookInfo>>('/book/list', data)
}

/** 获取我的所有账簿统计数据（后端返回 DataStatisticsDTO：recordList 为各账簿最新月度汇总） */
export function getMyDataStatistics() {
    return post<BookDetailedStatistics>('/book/getMyDataStatistics')
}

/** 获取指定账簿详细统计数据 */
export function getBookDetailedStatistics(data: DeleteBookParams) {
    return post<BookDetailedStatistics>('/book/getBookDetailedStatistics', data)
}

// ==================== 年度报告（MR-09） ====================

/** 年度报告查询参数 */
export interface AnnualReportParams {
    /** 年份；缺省时后端取最近一个有数据的年份 */
    year?: number
}

/** 年度报告单月汇总点 */
export interface AnnualMonthPoint {
    /** 月份 1-12 */
    month: number
    /** 当月总资产（跨账簿合计） */
    totalAsset: number
    /** 当月总负债（跨账簿合计） */
    totalLiability: number
    /** 当月净资产（跨账簿合计） */
    netAsset: number
}

/** 最佳 / 最差月份高亮 */
export interface AnnualMonthHighlight {
    /** 变化发生的月份（后一个月） */
    month: number
    /** 相对上一个有记录月份的净资产变化金额 */
    netAssetChange: number
    /** 变化率（百分比）；基准为 0 时为 null */
    changeRate?: number | null
}

/** 年度备注 */
export interface AnnualNote {
    month: number
    bookId: string
    bookName: string
    note: string
}

/** 单个账簿的年度摘要 */
export interface AnnualBookSummary {
    bookId: string
    bookName: string
    /** 当年有记录的月份数 */
    recordedMonths: number
    /** 首个有记录月份的净资产 */
    netAssetStart: number
    /** 最后有记录月份的净资产 */
    netAssetEnd: number
    totalAssetEnd: number
    totalLiabilityEnd: number
}

/** 全用户跨账簿年度报告 */
export interface AnnualReport {
    /** 报告年份 */
    year: number
    /** 有月度汇总记录的全部年份（降序） */
    availableYears: number[]
    /** 在册账簿数量 */
    bookCount: number
    /** 报告年份的月度明细记录条数 */
    itemCount: number
    /** 有记录的月份数 */
    recordedMonths: number
    /** 首个有记录月份 */
    startMonth?: number | null
    /** 最后一个有记录月份 */
    endMonth?: number | null
    netAssetStart: number
    netAssetEnd: number
    totalAssetEnd: number
    totalLiabilityEnd: number
    netAssetChange: number
    /** 年初到年末的变化率（百分比）；年初为 0 时为 null */
    netAssetChangeRate?: number | null
    /** 上一年末净资产；上一年无记录时为 null */
    prevYearNetAssetEnd?: number | null
    /** 年末相对上年末的变化率（百分比） */
    netAssetYoy?: number | null
    bestMonth?: AnnualMonthHighlight | null
    worstMonth?: AnnualMonthHighlight | null
    /** 有记录月份的汇总点（升序，可能缺月） */
    months: AnnualMonthPoint[]
    /** 年度备注汇总 */
    notes: AnnualNote[]
    /** 各账簿摘要（按年末净资产降序） */
    books: AnnualBookSummary[]
}

/** 获取全用户跨账簿年度报告 */
export function getAnnualReport(data?: AnnualReportParams) {
    return post<AnnualReport>('/book/getAnnualReport', data ?? {})
}
