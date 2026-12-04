//! 财务记账相关请求/响应 DTO
//!
//! 对应 Java DTO:
//! - `com.dcz.mrecord.dto.MonthRecordDTO`
//! - `com.dcz.mrecord.dto.MonthItemDTO`
//! - `com.dcz.mrecord.dto.FinBookRecordDTO`
//! - `com.dcz.mrecord.dto.FinTempItemDTO`
//! - `com.dcz.mrecord.dto.QueryFinBookDTO`
//! - `com.dcz.mrecord.dto.ExportBookDTO`
//! - `com.dcz.mrecord.dto.DataStatisticsDTO`
//!
//! 金额序列化约定：响应中的 `Decimal` 字段统一输出 **JSON 数字**（见
//! [`crate::common::money::serialize_decimal_as_number`]），对齐 Java Jackson
//! 对 `BigDecimal` 的默认行为与前端 `number` 类型；请求金额兼容数字与字符串。

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::page_info::PageInfo;
use crate::common::money::{
    deserialize_optional_decimal_from_number_or_string, serialize_decimal_as_number,
    serialize_optional_decimal_as_number,
};

// ==================== 请求 DTO ====================

/// 月度汇总查询 / 保存请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthRecordDto {
    /// 账簿 ID
    pub book_id: String,
    /// 年份
    pub year: Option<i32>,
    /// 月份
    pub month: Option<i32>,
    /// 备注
    pub note: Option<String>,
}

/// 月度明细保存请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthItemDto {
    /// 账簿 ID
    pub book_id: String,
    /// 年份
    pub year: Option<i32>,
    /// 月份
    pub month: Option<i32>,
    /// 明细列表
    pub item_list: Option<Vec<MonthItemEntry>>,
    /// 备注
    pub note: Option<String>,
}

/// 月度明细条目（用于 MonthItemDto 内嵌列表）
///
/// 对应 Java 实体 `com.dcz.mrecord.entity.FinMonthItemRecord`（在 Java 侧直接作为
/// DTO 条目使用）。逐项的 `book_id` / `year` / `month` 与 Java 实体字段一一对应，
/// 由 `handler::fin_month_item_record::validate_item_entry` 按
/// `FinMonthItemRecordServiceImpl.checkFinItemList` 的语义逐项校验。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthItemEntry {
    /// 主键 ID（更新时传）
    pub id: Option<String>,
    /// 关联模板项 ID，FIN_TEMPLATE_ITEM.MR_ID
    pub template_item_id: String,
    /// 当月该记账项实际金额
    ///
    /// 可空：缺失 / null 时由 [`crate::common::money::deserialize_optional_decimal_from_number_or_string`]
    /// 解析为 `None`，交由业务层校验（对齐 Java `itemValue == null` 判断），
    /// 不再依赖反序列化的裸 400 错误。
    #[serde(
        default,
        deserialize_with = "deserialize_optional_decimal_from_number_or_string"
    )]
    pub item_value: Option<Decimal>,
    /// 逐项账簿 ID（更新时必填；插入时以 DTO 级 `book_id` 为准——与 Java 插入时
    /// 先用 DTO 值覆盖逐项字段的行为等价）
    #[serde(default)]
    pub book_id: Option<String>,
    /// 逐项统计年份
    #[serde(default)]
    pub year: Option<i32>,
    /// 逐项统计月份
    #[serde(default)]
    pub month: Option<i32>,
}

/// 历史数据导入请求（MR-08）
///
/// 对应 Java 无（Rust 新增能力）。前端解析 CSV 并完成账户映射后一次性提交，
/// 后端在单事务内创建缺失模板项、写入各月明细并重算月度汇总。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportHistoryDto {
    /// 目标账簿 ID
    pub book_id: String,
    /// 冲突策略：skip 跳过已有月份，overwrite 覆盖已有月份
    pub policy: String,
    /// CSV 明细行（长表）
    pub rows: Vec<ImportHistoryRow>,
    /// CSV 账户名到模板项的映射
    pub mappings: Vec<ImportHistoryMapping>,
}

/// 历史数据导入明细行
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportHistoryRow {
    /// CSV 行号（用于报错定位，可选）
    #[serde(default)]
    pub line: Option<usize>,
    /// 年份
    pub year: i32,
    /// 月份 1-12
    pub month: i32,
    /// CSV 中的账户名
    pub source_name: String,
    /// 金额
    #[serde(
        default,
        deserialize_with = "deserialize_optional_decimal_from_number_or_string"
    )]
    pub value: Option<Decimal>,
    /// 备注（同一月份取第一个非空值）
    #[serde(default)]
    pub note: Option<String>,
}

/// 历史数据导入的账户映射
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportHistoryMapping {
    /// CSV 中的账户名
    pub source_name: String,
    /// 映射到已有模板项时传 ID
    #[serde(default)]
    pub template_item_id: Option<String>,
    /// 新建模板项时传名称
    #[serde(default)]
    pub new_item_name: Option<String>,
    /// 新建模板项类型：-1 负债，0 仅记录，1 资产
    #[serde(default)]
    pub new_item_type: Option<i32>,
}

/// 历史数据导入结果
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ImportHistoryResult {
    /// 涉及月份总数
    pub total_months: usize,
    /// 实际导入月份数
    pub imported_months: usize,
    /// 因已存在而跳过的月份（yyyy-MM）
    pub skipped_months: Vec<String>,
    /// 新建模板项数量
    pub created_items: usize,
    /// 写入明细行数
    pub row_count: usize,
    /// 各月份处理结果
    pub months: Vec<ImportMonthResult>,
}

/// 单个月份的导入结果
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ImportMonthResult {
    /// 年份
    pub year: i32,
    /// 月份
    pub month: i32,
    /// imported / skipped
    pub status: String,
    /// 该月写入行数
    pub row_count: usize,
}

/// 创建 / 复制账本模板项请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinTempItemDto {
    /// 账本 ID
    pub book_id: String,
    /// 旧账簿 ID（复制场景）
    pub old_book_id: Option<String>,
    /// 账本模板项列表
    pub item_list: Option<Vec<TemplateItemEntry>>,
}

/// 模板项条目（用于 FinTempItemDto 内嵌列表）
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TemplateItemEntry {
    /// 主键 ID（更新时传）
    pub id: Option<String>,
    /// 记账项名称，如"招行储蓄卡"、"花呗"
    pub item_name: String,
    /// 账簿类型（-1:负债，0:不统计仅记录，1:资产）
    ///
    /// 可空：缺失时由业务层校验（对齐 Java `itemType == null` → FIN_ITEM_TEMP_TYPE_IS_NOT），
    /// 不再依赖反序列化的裸 400。
    #[serde(default)]
    pub item_type: Option<i32>,
    /// 图标标识；兼容前端旧请求未传 icon 的模板项，等同 Java 端空字符串默认值。
    #[serde(default)]
    pub icon: String,
    /// 展示排序号
    pub sort: String,
}

/// 归档 / 恢复账本模板项请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveTempItemDto {
    /// 账本 ID
    pub book_id: String,
    /// 模板项 ID
    pub template_item_id: String,
    /// true 归档，false 恢复
    pub archived: bool,
}

/// 删除账本模板项请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteTempItemDto {
    /// 账本 ID
    pub book_id: String,
    /// 模板项 ID
    pub template_item_id: String,
}

/// 创建 / 更新账簿请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUpdateBookDto {
    /// 主键 ID（更新时传）
    pub id: Option<String>,
    /// 账簿名称
    pub book_name: String,
}

/// 查询账簿请求参数（继承分页参数）
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryFinBookDto {
    /// 分页参数
    #[serde(flatten)]
    pub page: PageInfo,
    /// 账簿名称（模糊匹配）
    pub name: Option<String>,
}

/// 账簿导出请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportBookDto {
    /// 账簿 ID，不传则导出全部账簿
    pub book_id: Option<String>,
    /// 导出起始年月，格式 yyyyMM，不传则从最早数据开始
    pub start_year_month: Option<String>,
    /// 导出结束年月，格式 yyyyMM，不传则到最新数据结束
    pub end_year_month: Option<String>,
}

// ==================== 响应 DTO ====================

/// 账簿列表响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinBookResponse {
    pub id: String,
    pub book_name: String,
    pub create_time: String,
    pub update_time: Option<String>,
    /// 当前用户对该账簿的角色（MR-06）：owner / editor / viewer。
    pub role: String,
}

impl From<crate::entity::fin_book::Model> for FinBookResponse {
    fn from(m: crate::entity::fin_book::Model) -> Self {
        Self::from_book_with_role(m, "owner")
    }
}

impl FinBookResponse {
    /// 按当前用户角色构造账簿响应；列表接口用它对共享账簿标注角色。
    pub fn from_book_with_role(m: crate::entity::fin_book::Model, role: &str) -> Self {
        Self {
            id: m.id,
            book_name: m.book_name,
            create_time: m.create_time.format("%Y-%m-%d %H:%M:%S").to_string(),
            update_time: m
                .update_time
                .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()),
            role: role.to_string(),
        }
    }
}

/// 账簿最新月度统计响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinBookRecordResponse {
    pub book_id: String,
    pub book_name: String,
    pub id: String,
    pub year: i32,
    pub month: i32,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_asset: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_liability: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub month_on_month: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub year_on_year: Decimal,
    pub note: Option<String>,
    pub create_time: String,
    pub update_time: Option<String>,
}

impl FinBookRecordResponse {
    pub fn new(
        book_id: String,
        book_name: String,
        record: crate::entity::fin_month_record::Model,
    ) -> Self {
        Self {
            book_id,
            book_name,
            id: record.id,
            year: record.year,
            month: record.month,
            total_asset: record.total_asset,
            total_liability: record.total_liability,
            net_asset: record.net_asset,
            month_on_month: record.month_on_month,
            year_on_year: record.year_on_year,
            note: record.note,
            create_time: record.create_time.format("%Y-%m-%d %H:%M:%S").to_string(),
            update_time: record
                .update_time
                .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()),
        }
    }
}

/// 模板项列表响应
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TemplateItemResponse {
    pub id: String,
    pub book_id: String,
    pub item_name: String,
    pub item_type: i32,
    pub icon: String,
    pub sort: String,
    /// 归档标识（0-正常，1-已归档）
    pub archived: i32,
}

impl From<crate::entity::fin_template_item::Model> for TemplateItemResponse {
    fn from(m: crate::entity::fin_template_item::Model) -> Self {
        Self {
            id: m.id,
            book_id: m.book_id,
            item_name: m.item_name,
            item_type: m.item_type,
            icon: m.icon,
            sort: m.sort,
            archived: m.archived,
        }
    }
}

/// 月度汇总响应
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MonthRecordResponse {
    pub id: String,
    pub book_id: String,
    pub year: i32,
    pub month: i32,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_asset: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_liability: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub month_on_month: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub year_on_year: Decimal,
    pub note: Option<String>,
    /// 创建人
    pub create_by: Option<String>,
    /// 创建时间
    pub create_time: String,
    /// 更新人
    pub update_by: Option<String>,
    /// 更新时间
    pub update_time: Option<String>,
}

impl From<crate::entity::fin_month_record::Model> for MonthRecordResponse {
    fn from(m: crate::entity::fin_month_record::Model) -> Self {
        Self {
            id: m.id,
            book_id: m.book_id,
            year: m.year,
            month: m.month,
            total_asset: m.total_asset,
            total_liability: m.total_liability,
            net_asset: m.net_asset,
            month_on_month: m.month_on_month,
            year_on_year: m.year_on_year,
            note: m.note,
            create_by: m.create_by,
            create_time: m.create_time.format("%Y-%m-%d %H:%M:%S").to_string(),
            update_by: m.update_by,
            update_time: m
                .update_time
                .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()),
        }
    }
}

/// 月度明细项响应
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MonthItemRecordResponse {
    pub id: String,
    pub book_id: String,
    pub year: i32,
    pub month: i32,
    pub template_item_id: String,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub item_value: Decimal,
    /// 创建人
    pub create_by: Option<String>,
    /// 创建时间
    pub create_time: Option<String>,
    /// 更新人
    pub update_by: Option<String>,
    /// 更新时间
    pub update_time: Option<String>,
}

impl From<crate::entity::fin_month_item_record::Model> for MonthItemRecordResponse {
    fn from(m: crate::entity::fin_month_item_record::Model) -> Self {
        Self {
            id: m.id,
            book_id: m.book_id,
            year: m.year,
            month: m.month,
            template_item_id: m.template_item_id,
            item_value: m.item_value,
            create_by: m.create_by,
            create_time: Some(m.create_time.format("%Y-%m-%d %H:%M:%S").to_string()),
            update_by: m.update_by,
            update_time: m
                .update_time
                .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()),
        }
    }
}

/// 数据统计响应（泛型，支持普通记录和备份记录）
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DataStatisticsResponse<T>
where
    T: Serialize,
{
    /// 开始年月，格式 yyyyMM
    pub start_year_month: String,
    /// 结束年月，格式 yyyyMM
    pub end_year_month: String,
    /// 各账户最新月份统计数据
    pub record_list: Vec<T>,
}

// ==================== 年度报告 ====================

/// 年度报告查询请求。
///
/// 对应 Java: 无（MR-09 新增，Java 已冻结，仅 Rust 实现）。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnualReportDto {
    /// 年份；缺省时取用户最近一个有数据的年份
    pub year: Option<i32>,
}

/// 年度报告中的单月跨账簿汇总点。
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AnnualMonthPoint {
    pub month: i32,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_asset: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_liability: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset: Decimal,
}

/// 最佳 / 最差月份高亮（按相邻两个有记录月份的净资产变化额比较）。
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AnnualMonthHighlight {
    /// 变化发生的月份（后一个月）
    pub month: i32,
    /// 相对上一个有记录月份的净资产变化金额
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_change: Decimal,
    /// 变化率；上一个有记录月份净资产为 0 时为 null
    #[serde(serialize_with = "serialize_optional_decimal_as_number")]
    pub change_rate: Option<Decimal>,
}

/// 年度备注（按账簿汇总）。
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AnnualNote {
    pub month: i32,
    pub book_id: String,
    pub book_name: String,
    pub note: String,
}

/// 单个账簿在报告年份内的摘要（仅统计该账簿在当年有月度汇总记录的月份）。
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AnnualBookSummary {
    pub book_id: String,
    pub book_name: String,
    /// 该账簿在当年有记录的月份数
    pub recorded_months: usize,
    /// 该账簿当年首个有记录月份的净资产
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_start: Decimal,
    /// 该账簿当年最后一个有记录月份的净资产
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_end: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_asset_end: Decimal,
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_liability_end: Decimal,
}

/// 年度报告响应（全用户跨账簿汇总）。
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AnnualReportResponse {
    /// 报告年份
    pub year: i32,
    /// 该用户有月度汇总记录的全部年份（降序）
    pub available_years: Vec<i32>,
    /// 在册账簿数量
    pub book_count: usize,
    /// 报告年份的月度明细记录条数
    pub item_count: u64,
    /// 有月度汇总记录的月份数（跨账簿按月去重）
    pub recorded_months: usize,
    /// 首个有记录月份（1-12）
    pub start_month: Option<i32>,
    /// 最后一个有记录的月份（1-12）
    pub end_month: Option<i32>,
    /// 年初（首个有记录月份）净资产合计
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_start: Decimal,
    /// 年末（最后有记录月份）净资产合计
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_end: Decimal,
    /// 年末总资产合计
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_asset_end: Decimal,
    /// 年末总负债合计
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub total_liability_end: Decimal,
    /// 年初到年末的净资产变化额
    #[serde(serialize_with = "serialize_decimal_as_number")]
    pub net_asset_change: Decimal,
    /// 年初到年末的净资产变化率；年初净资产为 0 时为 null
    #[serde(serialize_with = "serialize_optional_decimal_as_number")]
    pub net_asset_change_rate: Option<Decimal>,
    /// 上一年最后一个有记录月份的净资产；上一年无记录时为 null
    #[serde(serialize_with = "serialize_optional_decimal_as_number")]
    pub prev_year_net_asset_end: Option<Decimal>,
    /// 年末净资产相对上年末的变化率；上一年无记录或上年末为 0 时为 null
    #[serde(serialize_with = "serialize_optional_decimal_as_number")]
    pub net_asset_yoy: Option<Decimal>,
    /// 净资产增长最多的月份
    pub best_month: Option<AnnualMonthHighlight>,
    /// 净资产下降最多的月份
    pub worst_month: Option<AnnualMonthHighlight>,
    /// 12 个月内的有记录月份汇总点（升序）
    pub months: Vec<AnnualMonthPoint>,
    /// 年度备注汇总（按月份、账簿名升序）
    pub notes: Vec<AnnualNote>,
    /// 各账簿摘要（按年末净资产降序）
    pub books: Vec<AnnualBookSummary>,
}
