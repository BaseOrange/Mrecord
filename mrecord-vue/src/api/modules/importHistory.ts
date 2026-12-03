import {post} from '@/utils/request'

// ==================== 类型定义 ====================

/** 历史导入的单行数据 */
export interface ImportHistoryRow {
    /** CSV 行号，用于后端报错定位 */
    line?: number
    /** 年份 */
    year: number
    /** 月份 1-12 */
    month: number
    /** CSV 中的账户名 */
    sourceName: string
    /** 金额（非负数） */
    value: number
    /** 备注（同一月份取第一个非空值） */
    note?: string
}

/** CSV 账户到模板项的映射 */
export interface ImportHistoryMapping {
    /** CSV 中的账户名 */
    sourceName: string
    /** 映射到已有模板项时传 ID */
    templateItemId?: string
    /** 新建模板项时传名称 */
    newItemName?: string
    /** 新建模板项类型：-1 负债，0 仅记录，1 资产 */
    newItemType?: number
}

/** 历史数据导入请求 */
export interface ImportHistoryParams {
    /** 目标账簿 ID */
    bookId: string
    /** 冲突策略：skip 跳过已有月份，overwrite 覆盖已有月份 */
    policy: 'skip' | 'overwrite'
    /** 明细行 */
    rows: ImportHistoryRow[]
    /** 账户映射 */
    mappings: ImportHistoryMapping[]
}

/** 单个月份的导入结果 */
export interface ImportMonthResult {
    year: number
    month: number
    /** imported / skipped */
    status: 'imported' | 'skipped'
    rowCount: number
}

/** 历史数据导入结果 */
export interface ImportHistoryResult {
    /** 涉及月份总数 */
    totalMonths: number
    /** 实际导入月份数 */
    importedMonths: number
    /** 因已存在而跳过的月份（yyyy-MM） */
    skippedMonths: string[]
    /** 新建模板项数量 */
    createdItems: number
    /** 写入明细行数 */
    rowCount: number
    /** 各月份处理结果 */
    months: ImportMonthResult[]
}

// ==================== 接口方法 ====================

/**
 * 批量导入历史月度数据。
 *
 * 后端在单事务内创建缺失模板项、写入明细、重算汇总；任一失败全部回滚。
 */
export function importHistory(data: ImportHistoryParams) {
    return post<ImportHistoryResult>('/monthItem/importHistory', data)
}
