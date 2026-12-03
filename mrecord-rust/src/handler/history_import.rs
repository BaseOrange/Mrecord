//! 历史数据导入 HTTP 处理函数（MR-08）
//!
//! CSV 由前端解析并完成账户映射后，一次性提交结构化行；后端在单个事务内：
//! 1. 校验账簿归属、月份、金额、账户映射；
//! 2. 按需创建缺失的模板项（与明细写入同事务，失败一并回滚）；
//! 3. 按冲突策略跳过或覆盖已有月份；
//! 4. 写入明细、重算月度汇总与关联月份的环比/同比。
//!
//! 对应 Java：无（Rust 新增能力）。Java 后端已冻结在 v2.2.x，不实现该功能。

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::{Json, extract::State};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set, TransactionTrait};
use uuid::Uuid;

use crate::{
    AppState,
    common::{money::round_money, res_code::ResCode, result::ApiResponse, user_context::AuthUser},
    entity::{
        fin_month_item_record::{
            ActiveModel as MonthItemActive, Column as MonthItemCol, Entity as MonthItemEntity,
        },
        fin_month_record::{Column as MonthRecordCol, Entity as MonthRecordEntity},
        fin_template_item::{
            ActiveModel as TemplateItemActive, Column as TemplateItemCol,
            Entity as TemplateItemEntity,
        },
    },
    error::AppError,
    handler::fin_month_item_record::{
        calculate_month_record_data, check_book_ownership, recalculate_related_months,
        upsert_month_record,
    },
    model::finance::{
        ImportHistoryDto, ImportHistoryResult, ImportHistoryRow, ImportMonthResult, MonthItemEntry,
    },
};

/// 冲突策略：跳过已有月份。
const POLICY_SKIP: &str = "skip";
/// 冲突策略：覆盖已有月份。
const POLICY_OVERWRITE: &str = "overwrite";

/// 构造参数错误业务异常。
fn param_err(msg: impl Into<String>) -> AppError {
    AppError::Business {
        code: ResCode::ParamError.code().to_string(),
        message: msg.into(),
    }
}

/// 构造带 CSV 行号的参数错误，便于用户定位。
fn row_err(line: Option<usize>, msg: impl Into<String>) -> AppError {
    let msg = msg.into();
    match line {
        Some(line) => param_err(format!("第 {line} 行：{msg}")),
        None => param_err(msg),
    }
}

/// 格式化月份用于结果展示。
fn month_label(year: i32, month: i32) -> String {
    format!("{year:04}-{month:02}")
}

/// 校验新建模板项的账户类型。
fn validate_new_item_type(item_type: Option<i32>) -> Result<i32, AppError> {
    let item_type = item_type.ok_or_else(|| param_err("新建模板项必须选择类型"))?;
    if !(-1..=1).contains(&item_type) {
        return Err(param_err(
            "模板项类型只能是 -1（负债）/ 0（仅记录）/ 1（资产）",
        ));
    }
    Ok(item_type)
}

/// 历史数据导入：`POST /monthItem/importHistory`
pub async fn import_history(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<ImportHistoryDto>,
) -> Result<Json<ApiResponse<ImportHistoryResult>>, AppError> {
    let book_id = params.book_id.trim().to_string();
    if book_id.is_empty() {
        return Err(param_err("账簿ID不能为空"));
    }
    let policy = match params.policy.trim() {
        POLICY_SKIP => POLICY_SKIP,
        POLICY_OVERWRITE => POLICY_OVERWRITE,
        _ => return Err(param_err("冲突策略只能是 skip 或 overwrite")),
    };
    if params.rows.is_empty() {
        return Err(param_err("没有可导入的数据行"));
    }

    // ---------- 1. 事务外完成纯数据校验，尽早返回行级错误 ----------
    let mut seen_rows: HashSet<String> = HashSet::new();
    for row in &params.rows {
        if !(1900..=2100).contains(&row.year) {
            return Err(row_err(row.line, format!("年份 {} 超出有效范围", row.year)));
        }
        if !(1..=12).contains(&row.month) {
            return Err(row_err(row.line, format!("月份 {} 必须是 1-12", row.month)));
        }
        let source_name = row.source_name.trim();
        if source_name.is_empty() {
            return Err(row_err(row.line, "账户名不能为空"));
        }
        let value = row.value.ok_or_else(|| row_err(row.line, "金额不能为空"))?;
        if value < Decimal::ZERO {
            return Err(row_err(row.line, "金额不能为负数"));
        }
        let key = format!("{}|{}|{}", row.year, row.month, source_name);
        if !seen_rows.insert(key) {
            return Err(row_err(
                row.line,
                format!("{}-{} 的账户「{source_name}」重复出现", row.year, row.month),
            ));
        }
    }

    let mut mapping_sources: HashSet<String> = HashSet::new();
    for mapping in &params.mappings {
        let source_name = mapping.source_name.trim();
        if source_name.is_empty() {
            return Err(param_err("映射中的账户名不能为空"));
        }
        if !mapping_sources.insert(source_name.to_string()) {
            return Err(param_err(format!("账户「{source_name}」重复映射")));
        }
        let has_existing = mapping
            .template_item_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|id| !id.is_empty());
        let has_new = mapping
            .new_item_name
            .as_deref()
            .map(str::trim)
            .is_some_and(|name| !name.is_empty());
        if has_existing == has_new {
            return Err(param_err(format!(
                "账户「{source_name}」必须且只能选择已有模板项或新建模板项"
            )));
        }
        if has_new {
            validate_new_item_type(mapping.new_item_type)?;
        }
    }

    // ---------- 2. 单事务写入 ----------
    let txn = state.db.begin().await?;
    check_book_ownership(&txn, &book_id, &user_id).await?;

    let mut template_items = TemplateItemEntity::find()
        .filter(TemplateItemCol::BookId.eq(&book_id))
        .filter(TemplateItemCol::IsDeleted.eq(0))
        .all(&txn)
        .await?;

    let existing_ids: HashSet<String> = template_items.iter().map(|item| item.id.clone()).collect();
    let existing_names: HashSet<String> = template_items
        .iter()
        .map(|item| item.item_name.trim().to_string())
        .collect();
    let mut next_sort = template_items
        .iter()
        .filter_map(|item| item.sort.trim().parse::<i64>().ok())
        .max()
        .unwrap_or(0)
        + 1;

    let mut target_by_source: HashMap<String, String> = HashMap::new();
    let mut used_targets: HashSet<String> = HashSet::new();
    let mut created_items = 0usize;
    let mut new_names: HashSet<String> = HashSet::new();

    for mapping in &params.mappings {
        let source_name = mapping.source_name.trim().to_string();
        let target_id = if let Some(template_item_id) = mapping
            .template_item_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            if !existing_ids.contains(template_item_id) {
                return Err(AppError::ResCode(ResCode::FinItemTempNotExist));
            }
            template_item_id.to_string()
        } else {
            let name = mapping
                .new_item_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .ok_or_else(|| param_err("新建模板项名称不能为空"))?;
            if existing_names.contains(name) || !new_names.insert(name.to_string()) {
                return Err(param_err(format!("模板项「{name}」已存在，请直接映射")));
            }
            let item_type = validate_new_item_type(mapping.new_item_type)?;
            let active = TemplateItemActive {
                id: Set(Uuid::new_v4().simple().to_string()),
                book_id: Set(book_id.clone()),
                item_name: Set(name.to_string()),
                item_type: Set(item_type),
                icon: Set(String::new()),
                sort: Set(next_sort.to_string()),
                archived: Set(0),
                create_by: Set(Some(user_id.clone())),
                create_time: Set(chrono::Utc::now().naive_utc()),
                ..Default::default()
            };
            let created = active.insert(&txn).await?;
            next_sort += 1;
            created_items += 1;
            template_items.push(created.clone());
            created.id
        };

        if !used_targets.insert(target_id.clone()) {
            return Err(param_err(format!(
                "账户「{source_name}」与其他账户映射到了同一个模板项"
            )));
        }
        target_by_source.insert(source_name, target_id);
    }

    // 每个账户都必须有映射；未出现在映射表里的账户直接报错。
    for row in &params.rows {
        if !target_by_source.contains_key(row.source_name.trim()) {
            return Err(row_err(
                row.line,
                format!("账户「{}」尚未映射到模板项", row.source_name.trim()),
            ));
        }
    }

    // ---------- 3. 按月分组、按时间升序处理（保证环比基数已就绪） ----------
    let mut months: BTreeMap<(i32, i32), Vec<&ImportHistoryRow>> = BTreeMap::new();
    for row in &params.rows {
        months.entry((row.year, row.month)).or_default().push(row);
    }

    let mut result = ImportHistoryResult {
        total_months: months.len(),
        imported_months: 0,
        skipped_months: Vec::new(),
        created_items,
        row_count: 0,
        months: Vec::new(),
    };

    for ((year, month), rows) in months {
        let existing_items = MonthItemEntity::find()
            .filter(MonthItemCol::BookId.eq(&book_id))
            .filter(MonthItemCol::Year.eq(year))
            .filter(MonthItemCol::Month.eq(month))
            .filter(MonthItemCol::IsDeleted.eq(0))
            .all(&txn)
            .await?;
        let has_month_record = MonthRecordEntity::find()
            .filter(MonthRecordCol::BookId.eq(&book_id))
            .filter(MonthRecordCol::Year.eq(year))
            .filter(MonthRecordCol::Month.eq(month))
            .filter(MonthRecordCol::IsDeleted.eq(0))
            .one(&txn)
            .await?
            .is_some();
        let exists = !existing_items.is_empty() || has_month_record;

        if exists && policy == POLICY_SKIP {
            result.skipped_months.push(month_label(year, month));
            result.months.push(ImportMonthResult {
                year,
                month,
                status: "skipped".to_string(),
                row_count: 0,
            });
            continue;
        }

        if exists {
            // 覆盖模式：软删除当月旧明细，保留历史行但不再参与查询与统计。
            for item in &existing_items {
                let mut active: MonthItemActive = item.clone().into();
                active.is_deleted = Set(1);
                active.update_by = Set(Some(user_id.clone()));
                active.update_time = Set(Some(chrono::Utc::now().naive_utc()));
                active.update(&txn).await?;
            }
        }

        let note = rows
            .iter()
            .filter_map(|row| row.note.as_deref())
            .map(str::trim)
            .find(|note| !note.is_empty())
            .map(str::to_string);

        let mut entries: Vec<MonthItemEntry> = Vec::with_capacity(rows.len());
        for row in &rows {
            let source_name = row.source_name.trim();
            let template_item_id = target_by_source
                .get(source_name)
                .expect("映射已在写入前校验")
                .clone();
            let item_value = round_money(row.value.unwrap_or(Decimal::ZERO));
            let active = MonthItemActive {
                id: Set(Uuid::new_v4().simple().to_string()),
                year: Set(year),
                month: Set(month),
                book_id: Set(book_id.clone()),
                template_item_id: Set(template_item_id.clone()),
                item_value: Set(item_value),
                create_by: Set(Some(user_id.clone())),
                create_time: Set(chrono::Utc::now().naive_utc()),
                ..Default::default()
            };
            active.insert(&txn).await?;
            entries.push(MonthItemEntry {
                id: None,
                template_item_id,
                item_value: Some(item_value),
                book_id: Some(book_id.clone()),
                year: Some(year),
                month: Some(month),
            });
        }

        let calculated =
            calculate_month_record_data(&txn, &book_id, year, month, &entries, &template_items)
                .await?;
        let curr_record =
            upsert_month_record(&txn, &book_id, year, month, &user_id, note, &calculated).await?;
        recalculate_related_months(&txn, &book_id, year, month, &user_id, &curr_record).await?;

        result.imported_months += 1;
        result.row_count += rows.len();
        result.months.push(ImportMonthResult {
            year,
            month,
            status: "imported".to_string(),
            row_count: rows.len(),
        });
    }

    txn.commit().await?;
    Ok(Json(ApiResponse::success(result)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppState;
    use crate::service::{
        cancel_cleanup_task::CancelCleanupTask, email::EmailService,
        export_task::ExportTaskService, monthly_reminder_task::MonthlyReminderTask,
        sys_config::SysConfigService, sys_user_operate_log::SysUserOperateLogService,
        yearly_summary_task::YearlySummaryTask,
    };
    use axum::extract::State;
    use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};

    /// 用完整 schema + 迁移建内存库，并写入一个属于 u1 的账簿与两个模板项。
    async fn setup_db() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("连接内存库失败");
        db.execute_unprepared(include_str!("../../schema.sql"))
            .await
            .expect("初始化 schema 失败");
        crate::migration::run(&db).await.expect("执行迁移失败");
        db.execute_unprepared(
            "INSERT INTO FIN_BOOK (MR_ID, MR_USER_ID, MR_BOOK_NAME) VALUES ('bk1', 'u1', '我的账簿');
             INSERT INTO FIN_TEMPLATE_ITEM (MR_ID, MR_BOOK_ID, MR_ITEM_NAME, MR_ITEM_TYPE, MR_ICON, MR_SORT)
                 VALUES ('t-asset', 'bk1', '资产A', 1, '', '1');
             INSERT INTO FIN_TEMPLATE_ITEM (MR_ID, MR_BOOK_ID, MR_ITEM_NAME, MR_ITEM_TYPE, MR_ICON, MR_SORT)
                 VALUES ('t-liability', 'bk1', '负债B', -1, '', '2');",
        )
        .await
        .expect("写入种子数据失败");
        db
    }

    /// 用内存库构造最小可用的 `AppState`（handler 只用到 db 与 AuthUser）。
    fn test_state(db: DatabaseConnection) -> AppState {
        let config_service = SysConfigService::new();
        let email_service = EmailService::new(config_service.clone());
        AppState {
            db,
            jwt_secret: "test-secret".to_string(),
            activate_token_secret: "test-secret".to_string(),
            reset_pwd_token_secret: "test-secret".to_string(),
            jwt_expire_secs: 604800,
            config_service,
            email_service: email_service.clone(),
            export_task_service: ExportTaskService::new(email_service.clone()),
            operate_log_service: SysUserOperateLogService::new(),
            monthly_reminder_task: MonthlyReminderTask::new(email_service.clone()),
            yearly_summary_task: YearlySummaryTask::new(email_service.clone()),
            cancel_cleanup_task: CancelCleanupTask::new(),
            started_at: std::time::Instant::now(),
        }
    }

    fn row(
        year: i32,
        month: i32,
        source: &str,
        value: i64,
        note: Option<&str>,
    ) -> ImportHistoryRow {
        ImportHistoryRow {
            line: Some(2),
            year,
            month,
            source_name: source.to_string(),
            value: Some(Decimal::from(value)),
            note: note.map(str::to_string),
        }
    }

    fn mapping_existing(source: &str, id: &str) -> crate::model::finance::ImportHistoryMapping {
        crate::model::finance::ImportHistoryMapping {
            source_name: source.to_string(),
            template_item_id: Some(id.to_string()),
            new_item_name: None,
            new_item_type: None,
        }
    }

    fn dto(
        rows: Vec<ImportHistoryRow>,
        mappings: Vec<crate::model::finance::ImportHistoryMapping>,
        policy: &str,
    ) -> ImportHistoryDto {
        ImportHistoryDto {
            book_id: "bk1".to_string(),
            policy: policy.to_string(),
            rows,
            mappings,
        }
    }

    async fn query_i64(db: &DatabaseConnection, sql: &str) -> i64 {
        let row = db
            .query_one_raw(Statement::from_string(DbBackend::Sqlite, sql))
            .await
            .unwrap()
            .unwrap();
        row.try_get::<i64>("", "v").unwrap()
    }

    #[tokio::test]
    async fn imports_months_and_recalculates_summary() {
        let db = setup_db().await;
        let state = test_state(db.clone());
        let dto = dto(
            vec![
                row(2026, 1, "资产A", 1000, Some("一月")),
                row(2026, 1, "负债B", 200, None),
                row(2026, 2, "资产A", 1200, None),
                row(2026, 2, "负债B", 300, None),
            ],
            vec![
                mapping_existing("资产A", "t-asset"),
                mapping_existing("负债B", "t-liability"),
            ],
            POLICY_SKIP,
        );

        let Json(resp) = import_history(AuthUser("u1".into()), State(state), Json(dto))
            .await
            .expect("导入失败");
        let result = resp.data.unwrap();
        assert_eq!(result.imported_months, 2);
        assert_eq!(result.row_count, 4);
        assert_eq!(result.skipped_months.len(), 0);

        assert_eq!(
            query_i64(
                &db,
                "SELECT COUNT(*) AS v FROM FIN_MONTH_ITEM_RECORD WHERE MR_IS_DELETED = 0"
            )
            .await,
            4
        );
        assert_eq!(
            query_i64(&db, "SELECT CAST(MR_NET_ASSET AS INTEGER) AS v FROM FIN_MONTH_RECORD WHERE MR_YEAR=2026 AND MR_MONTH=1").await,
            800
        );
        assert_eq!(
            query_i64(&db, "SELECT CAST(MR_NET_ASSET AS INTEGER) AS v FROM FIN_MONTH_RECORD WHERE MR_YEAR=2026 AND MR_MONTH=2").await,
            900
        );
        // 2 月环比 = (900-800)/800*100 = 12.5
        assert_eq!(
            query_i64(&db, "SELECT CAST(MR_MONTH_ON_MONTH * 10 AS INTEGER) AS v FROM FIN_MONTH_RECORD WHERE MR_YEAR=2026 AND MR_MONTH=2").await,
            125
        );
        // 备注取第一个非空值
        let note = db
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT MR_NOTE AS v FROM FIN_MONTH_RECORD WHERE MR_YEAR=2026 AND MR_MONTH=1",
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(note.try_get::<String>("", "v").unwrap(), "一月");
    }

    #[tokio::test]
    async fn skip_policy_leaves_existing_month_untouched() {
        let db = setup_db().await;
        let state = test_state(db.clone());
        let first = dto(
            vec![row(2026, 1, "资产A", 1000, None)],
            vec![mapping_existing("资产A", "t-asset")],
            POLICY_SKIP,
        );
        let _ = import_history(AuthUser("u1".into()), State(state.clone()), Json(first))
            .await
            .unwrap();

        let second = dto(
            vec![row(2026, 1, "资产A", 9999, None)],
            vec![mapping_existing("资产A", "t-asset")],
            POLICY_SKIP,
        );
        let Json(resp) = import_history(AuthUser("u1".into()), State(state), Json(second))
            .await
            .unwrap();
        let result = resp.data.unwrap();
        assert_eq!(result.imported_months, 0);
        assert_eq!(result.skipped_months, vec!["2026-01".to_string()]);
        assert_eq!(
            query_i64(&db, "SELECT CAST(MR_ITEM_VALUE AS INTEGER) AS v FROM FIN_MONTH_ITEM_RECORD WHERE MR_IS_DELETED=0").await,
            1000
        );
    }

    #[tokio::test]
    async fn overwrite_policy_only_replaces_imported_months() {
        let db = setup_db().await;
        let state = test_state(db.clone());
        let first = dto(
            vec![
                row(2026, 1, "资产A", 1000, None),
                row(2026, 2, "资产A", 2000, None),
            ],
            vec![mapping_existing("资产A", "t-asset")],
            POLICY_SKIP,
        );
        let _ = import_history(AuthUser("u1".into()), State(state.clone()), Json(first))
            .await
            .unwrap();

        let second = dto(
            vec![row(2026, 1, "资产A", 500, None)],
            vec![mapping_existing("资产A", "t-asset")],
            POLICY_OVERWRITE,
        );
        let Json(resp) = import_history(AuthUser("u1".into()), State(state), Json(second))
            .await
            .unwrap();
        assert_eq!(resp.data.unwrap().imported_months, 1);

        let active_jan = query_i64(
            &db,
            "SELECT CAST(MR_ITEM_VALUE AS INTEGER) AS v FROM FIN_MONTH_ITEM_RECORD
             WHERE MR_YEAR=2026 AND MR_MONTH=1 AND MR_IS_DELETED=0",
        )
        .await;
        assert_eq!(active_jan, 500);
        // 未提交覆盖的 2 月保持不变
        let active_feb = query_i64(
            &db,
            "SELECT CAST(MR_ITEM_VALUE AS INTEGER) AS v FROM FIN_MONTH_ITEM_RECORD
             WHERE MR_YEAR=2026 AND MR_MONTH=2 AND MR_IS_DELETED=0",
        )
        .await;
        assert_eq!(active_feb, 2000);
    }

    #[tokio::test]
    async fn write_failure_rolls_back_everything() {
        let db = setup_db().await;
        // 第 2 个月插入时强制失败，验证第 1 个月与新建模板项一起回滚。
        db.execute_unprepared(
            "CREATE TRIGGER fail_feb BEFORE INSERT ON FIN_MONTH_ITEM_RECORD
             WHEN NEW.MR_MONTH = 2
             BEGIN SELECT RAISE(ABORT, 'forced'); END;",
        )
        .await
        .unwrap();
        let state = test_state(db.clone());
        let dto = dto(
            vec![
                row(2026, 1, "资产A", 1000, None),
                row(2026, 2, "资产A", 2000, None),
                row(2026, 1, "新账户C", 300, None),
            ],
            vec![
                mapping_existing("资产A", "t-asset"),
                crate::model::finance::ImportHistoryMapping {
                    source_name: "新账户C".to_string(),
                    template_item_id: None,
                    new_item_name: Some("新账户C".to_string()),
                    new_item_type: Some(1),
                },
            ],
            POLICY_SKIP,
        );

        let err = import_history(AuthUser("u1".into()), State(state), Json(dto))
            .await
            .expect_err("应当因触发器失败");
        assert!(matches!(err, AppError::Internal(_)));
        assert_eq!(
            query_i64(&db, "SELECT COUNT(*) AS v FROM FIN_MONTH_ITEM_RECORD").await,
            0
        );
        assert_eq!(
            query_i64(&db, "SELECT COUNT(*) AS v FROM FIN_MONTH_RECORD").await,
            0
        );
        // 事务内新建的模板项也必须回滚
        assert_eq!(
            query_i64(&db, "SELECT COUNT(*) AS v FROM FIN_TEMPLATE_ITEM").await,
            2
        );
    }

    #[tokio::test]
    async fn duplicate_row_reports_line_number() {
        let db = setup_db().await;
        let state = test_state(db.clone());
        let mut second = row(2026, 1, "资产A", 500, None);
        second.line = Some(3);
        let dto = dto(
            vec![row(2026, 1, "资产A", 1000, None), second],
            vec![mapping_existing("资产A", "t-asset")],
            POLICY_SKIP,
        );

        let err = import_history(AuthUser("u1".into()), State(state), Json(dto))
            .await
            .expect_err("重复行应当失败");
        match err {
            AppError::Business { message, .. } => {
                assert!(message.contains("第 3 行"), "实际提示：{message}");
                assert!(message.contains("重复"), "实际提示：{message}");
            }
            other => panic!("期望业务错误，实际：{other:?}"),
        }
        assert_eq!(
            query_i64(&db, "SELECT COUNT(*) AS v FROM FIN_MONTH_ITEM_RECORD").await,
            0
        );
    }
}
