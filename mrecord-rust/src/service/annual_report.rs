//! 年度报告聚合服务（MR-09）
//!
//! 对应 Java: 无（Java 已冻结，MR-09 仅在 Rust 线实现）。
//!
//! 口径与 [`crate::service::yearly_summary_task`] 保持一致：按用户维度跨账簿聚合，
//! 同一（账簿、年、月）存在历史重复行时以 `update_time` 最新的一条为准；某月净资产
//! 合计 = 该月各账簿净资产之和（账簿无该月记录则不参与）。这样报告页展示的数字与
//! 用户收到的年度总结邮件不会「打架」。
//!
//! 报告完全只读，不落库。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{Datelike, Local};
use rust_decimal::Decimal;
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
};

use crate::{
    common::money::calculate_growth_rate,
    entity::{
        fin_book::{Column as BookCol, Entity as BookEntity},
        fin_month_item_record::{Column as ItemCol, Entity as ItemEntity},
        fin_month_record::{Column as MonthRecordCol, Entity as MonthRecordEntity, Model},
    },
    error::AppError,
    model::finance::{
        AnnualBookSummary, AnnualMonthHighlight, AnnualMonthPoint, AnnualNote, AnnualReportResponse,
    },
    service::book_access::accessible_book_ids,
};

/// 年度报告聚合服务。
pub struct AnnualReportService;

impl AnnualReportService {
    /// 聚合用户在指定年份的全用户跨账簿年度报告。
    ///
    /// `requested_year` 为 `None` 时取用户最近一个有月度记录的年份；用户完全没有
    /// 数据时回退为当前年份，返回空报告（而不是报错），方便前端展示空态。
    pub async fn build(
        db: &DatabaseConnection,
        user_id: &str,
        requested_year: Option<i32>,
    ) -> Result<AnnualReportResponse, AppError> {
        // 在册账簿（自有 + 共享，MR-06）：用于账簿数量、名称映射与明细条数统计。
        let accessible_ids = accessible_book_ids(db, user_id).await?;
        let books = if accessible_ids.is_empty() {
            Vec::new()
        } else {
            BookEntity::find()
                .filter(BookCol::Id.is_in(accessible_ids.clone()))
                .filter(BookCol::IsDeleted.eq(0))
                .all(db)
                .await?
        };
        let book_count = books.len();
        let book_names: HashMap<String, String> = books
            .iter()
            .map(|book| (book.id.clone(), book.book_name.clone()))
            .collect();
        let book_ids: Vec<String> = books.iter().map(|book| book.id.clone()).collect();

        // 一次取全量月度汇总，既用于可用年份，也避免按年份多次查库。
        // MR-06：按 book_id 取（记录人可能是共享账簿的 editor）。
        let records = if book_ids.is_empty() {
            Vec::new()
        } else {
            MonthRecordEntity::find()
                .filter(MonthRecordCol::BookId.is_in(book_ids.clone()))
                .filter(MonthRecordCol::IsDeleted.eq(0))
                .order_by_asc(MonthRecordCol::Year)
                .order_by_asc(MonthRecordCol::Month)
                .order_by_asc(MonthRecordCol::UpdateTime)
                .all(db)
                .await?
        };

        let available_years: Vec<i32> = records
            .iter()
            .map(|record| record.year)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .rev()
            .collect();
        let year = requested_year
            .or_else(|| available_years.first().copied())
            .unwrap_or_else(|| Local::now().year());

        // 同一（账簿、年、月）只保留最新一条：升序遍历 update_time，后者覆盖前者。
        let mut latest: HashMap<(String, i32, i32), &Model> = HashMap::new();
        for record in &records {
            latest.insert((record.book_id.clone(), record.year, record.month), record);
        }

        // 明细条数：与年度邮件口径一致，按在册账簿 + 年份 + 未删除统计。
        let item_count = if book_ids.is_empty() {
            0
        } else {
            ItemEntity::find()
                .filter(ItemCol::Year.eq(year))
                .filter(ItemCol::BookId.is_in(book_ids.clone()))
                .filter(ItemCol::IsDeleted.eq(0))
                .count(db)
                .await?
        };

        let monthly = aggregate_months(&latest, year);
        let prev_monthly = aggregate_months(&latest, year - 1);

        if monthly.is_empty() {
            return Ok(empty_report(
                year,
                available_years,
                book_count,
                item_count,
                prev_monthly,
            ));
        }

        let (end_month, last_values) = monthly.iter().next_back().expect("monthly 非空");
        let (start_month, first_values) = monthly.iter().next().expect("monthly 非空");
        let net_asset_start = first_values.2;
        let net_asset_end = last_values.2;
        let total_asset_end = last_values.0;
        let total_liability_end = last_values.1;
        let net_asset_change = net_asset_end - net_asset_start;
        let net_asset_change_rate = (!net_asset_start.is_zero())
            .then(|| calculate_growth_rate(net_asset_end, net_asset_start));

        // 同比：年末净资产 vs 上一年最后一个有记录月份的净资产。
        let prev_year_net_asset_end = prev_monthly.iter().next_back().map(|(_, values)| values.2);
        let net_asset_yoy = prev_year_net_asset_end
            .filter(|value| !value.is_zero())
            .map(|prev| calculate_growth_rate(net_asset_end, prev));

        let months: Vec<AnnualMonthPoint> = monthly
            .iter()
            .map(
                |(month, (total_asset, total_liability, net_asset))| AnnualMonthPoint {
                    month: *month,
                    total_asset: *total_asset,
                    total_liability: *total_liability,
                    net_asset: *net_asset,
                },
            )
            .collect();

        let (best_month, worst_month) = month_highlights(&monthly);

        let mut notes: Vec<AnnualNote> = latest
            .values()
            .filter(|record| record.year == year)
            .filter_map(|record| {
                let note = record.note.as_deref()?.trim();
                if note.is_empty() {
                    return None;
                }
                Some(AnnualNote {
                    month: record.month,
                    book_id: record.book_id.clone(),
                    book_name: book_names
                        .get(&record.book_id)
                        .cloned()
                        .unwrap_or_else(|| "已删除账簿".to_string()),
                    note: note.to_string(),
                })
            })
            .collect();
        notes.sort_by(|a, b| {
            a.month
                .cmp(&b.month)
                .then_with(|| a.book_name.cmp(&b.book_name))
        });

        // 账簿拆分：仅列出当年有记录且仍在册的账簿。
        let mut by_book: HashMap<&str, Vec<&Model>> = HashMap::new();
        for record in latest.values().filter(|record| record.year == year) {
            by_book.entry(&record.book_id).or_default().push(record);
        }
        let mut book_summaries: Vec<AnnualBookSummary> = by_book
            .into_iter()
            .filter_map(|(book_id, mut records)| {
                let book_name = book_names.get(book_id)?.clone();
                records.sort_by_key(|record| record.month);
                let first = records.first()?;
                let last = records.last()?;
                Some(AnnualBookSummary {
                    book_id: book_id.to_string(),
                    book_name,
                    recorded_months: records.len(),
                    net_asset_start: first.net_asset,
                    net_asset_end: last.net_asset,
                    total_asset_end: last.total_asset,
                    total_liability_end: last.total_liability,
                })
            })
            .collect();
        book_summaries.sort_by(|a, b| b.net_asset_end.cmp(&a.net_asset_end));

        Ok(AnnualReportResponse {
            year,
            available_years,
            book_count,
            item_count,
            recorded_months: monthly.len(),
            start_month: Some(*start_month),
            end_month: Some(*end_month),
            net_asset_start,
            net_asset_end,
            total_asset_end,
            total_liability_end,
            net_asset_change,
            net_asset_change_rate,
            prev_year_net_asset_end,
            net_asset_yoy,
            best_month,
            worst_month,
            months,
            notes,
            books: book_summaries,
        })
    }
}

/// 按月份合计指定年份的净资产 / 总资产 / 总负债。
///
/// 返回 `BTreeMap<month, (total_asset, total_liability, net_asset)>`，按月份升序。
fn aggregate_months(
    latest: &HashMap<(String, i32, i32), &Model>,
    year: i32,
) -> BTreeMap<i32, (Decimal, Decimal, Decimal)> {
    let mut monthly: BTreeMap<i32, (Decimal, Decimal, Decimal)> = BTreeMap::new();
    for record in latest.values().filter(|record| record.year == year) {
        let entry =
            monthly
                .entry(record.month)
                .or_insert((Decimal::ZERO, Decimal::ZERO, Decimal::ZERO));
        entry.0 += record.total_asset;
        entry.1 += record.total_liability;
        entry.2 += record.net_asset;
    }
    monthly
}

/// 计算净资产增长最多 / 下降最多的月份（相邻两个有记录月份比较）。
///
/// 少于两个有记录月份时返回 `(None, None)`。
fn month_highlights(
    monthly: &BTreeMap<i32, (Decimal, Decimal, Decimal)>,
) -> (Option<AnnualMonthHighlight>, Option<AnnualMonthHighlight>) {
    let mut best: Option<AnnualMonthHighlight> = None;
    let mut worst: Option<AnnualMonthHighlight> = None;
    let mut prev: Option<(i32, Decimal)> = None;

    for (month, values) in monthly {
        let net_asset = values.2;
        if let Some((_, prev_net)) = prev {
            let change = net_asset - prev_net;
            let change_rate =
                (!prev_net.is_zero()).then(|| calculate_growth_rate(net_asset, prev_net));
            let highlight = AnnualMonthHighlight {
                month: *month,
                net_asset_change: change,
                change_rate,
            };
            if best
                .as_ref()
                .map_or(true, |current| change > current.net_asset_change)
            {
                best = Some(highlight.clone());
            }
            if worst
                .as_ref()
                .map_or(true, |current| change < current.net_asset_change)
            {
                worst = Some(highlight);
            }
        }
        prev = Some((*month, net_asset));
    }

    (best, worst)
}

/// 构造无数据年份的空报告。
fn empty_report(
    year: i32,
    available_years: Vec<i32>,
    book_count: usize,
    item_count: u64,
    prev_monthly: BTreeMap<i32, (Decimal, Decimal, Decimal)>,
) -> AnnualReportResponse {
    let prev_year_net_asset_end = prev_monthly.iter().next_back().map(|(_, values)| values.2);
    AnnualReportResponse {
        year,
        available_years,
        book_count,
        item_count,
        recorded_months: 0,
        start_month: None,
        end_month: None,
        net_asset_start: Decimal::ZERO,
        net_asset_end: Decimal::ZERO,
        total_asset_end: Decimal::ZERO,
        total_liability_end: Decimal::ZERO,
        net_asset_change: Decimal::ZERO,
        net_asset_change_rate: None,
        prev_year_net_asset_end,
        net_asset_yoy: None,
        best_month: None,
        worst_month: None,
        months: Vec::new(),
        notes: Vec::new(),
        books: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database};

    async fn setup_db() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("连接内存库失败");
        for ddl in [
            "CREATE TABLE IF NOT EXISTS FIN_BOOK (
                MR_ID TEXT PRIMARY KEY, MR_USER_ID TEXT, MR_BOOK_NAME TEXT,
                MR_CREATE_BY TEXT, MR_CREATE_TIME TEXT DEFAULT CURRENT_TIMESTAMP,
                MR_UPDATE_BY TEXT, MR_UPDATE_TIME TEXT, MR_IS_DELETED INTEGER DEFAULT 0
            )",
            "CREATE TABLE IF NOT EXISTS FIN_BOOK_MEMBER (
                MR_ID TEXT PRIMARY KEY, MR_BOOK_ID TEXT, MR_USER_ID TEXT, MR_ROLE TEXT,
                MR_STATUS TEXT, MR_INVITE_TOKEN TEXT, MR_INVITE_TIME TEXT, MR_JOIN_TIME TEXT,
                MR_CREATE_TIME TEXT DEFAULT CURRENT_TIMESTAMP, MR_UPDATE_TIME TEXT
            )",
            "CREATE TABLE IF NOT EXISTS FIN_MONTH_RECORD (
                MR_ID TEXT PRIMARY KEY, MR_USER_ID TEXT, MR_BOOK_ID TEXT,
                MR_YEAR INTEGER, MR_MONTH INTEGER,
                MR_TOTAL_ASSET REAL, MR_TOTAL_LIABILITY REAL, MR_NET_ASSET REAL,
                MR_MONTH_ON_MONTH REAL, MR_YEAR_ON_YEAR REAL, MR_NOTE TEXT,
                MR_CREATE_BY TEXT, MR_CREATE_TIME TEXT DEFAULT CURRENT_TIMESTAMP,
                MR_UPDATE_BY TEXT, MR_UPDATE_TIME TEXT, MR_IS_DELETED INTEGER DEFAULT 0
            )",
            "CREATE TABLE IF NOT EXISTS FIN_MONTH_ITEM_RECORD (
                MR_ID TEXT PRIMARY KEY, MR_YEAR INTEGER, MR_MONTH INTEGER, MR_BOOK_ID TEXT,
                MR_TEMPLATE_ITEM_ID TEXT, MR_ITEM_VALUE REAL,
                MR_CREATE_BY TEXT, MR_CREATE_TIME TEXT DEFAULT CURRENT_TIMESTAMP,
                MR_UPDATE_BY TEXT, MR_UPDATE_TIME TEXT, MR_IS_DELETED INTEGER DEFAULT 0
            )",
        ] {
            db.execute_unprepared(ddl).await.expect("建表失败");
        }
        db
    }

    async fn insert_book(db: &DatabaseConnection, id: &str, user_id: &str, name: &str) {
        db.execute_unprepared(&format!(
            "INSERT INTO FIN_BOOK (MR_ID, MR_USER_ID, MR_BOOK_NAME) VALUES ('{id}', '{user_id}', '{name}')"
        ))
        .await
        .unwrap();
    }

    #[allow(clippy::too_many_arguments)]
    async fn insert_record(
        db: &DatabaseConnection,
        id: &str,
        book_id: &str,
        year: i32,
        month: i32,
        asset: f64,
        liability: f64,
        net_asset: f64,
        note: Option<&str>,
        updated: &str,
    ) {
        let note_sql = match note {
            Some(value) => format!("'{value}'"),
            None => "NULL".to_string(),
        };
        db.execute_unprepared(&format!(
            "INSERT INTO FIN_MONTH_RECORD (MR_ID, MR_USER_ID, MR_BOOK_ID, MR_YEAR, MR_MONTH,
                 MR_TOTAL_ASSET, MR_TOTAL_LIABILITY, MR_NET_ASSET, MR_MONTH_ON_MONTH,
                 MR_YEAR_ON_YEAR, MR_NOTE, MR_UPDATE_TIME)
             VALUES ('{id}', 'u1', '{book_id}', {year}, {month}, {asset}, {liability}, {net_asset},
                 0, 0, {note_sql}, '{updated}')"
        ))
        .await
        .unwrap();
    }

    async fn insert_item(db: &DatabaseConnection, id: &str, book_id: &str, year: i32) {
        db.execute_unprepared(&format!(
            "INSERT INTO FIN_MONTH_ITEM_RECORD (MR_ID, MR_YEAR, MR_MONTH, MR_BOOK_ID,
                 MR_TEMPLATE_ITEM_ID, MR_ITEM_VALUE)
             VALUES ('{id}', {year}, 1, '{book_id}', 'tpl', 1)"
        ))
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn aggregates_across_books_and_keeps_latest_duplicate() {
        let db = setup_db().await;
        insert_book(&db, "b1", "u1", "家庭总账").await;
        insert_book(&db, "b2", "u1", "旅行账本").await;

        // 同一账簿同一月份的历史重复行：update_time 后者覆盖前者。
        insert_record(
            &db,
            "r1",
            "b1",
            2025,
            1,
            100.0,
            40.0,
            60.0,
            None,
            "2025-02-01 00:00:00",
        )
        .await;
        insert_record(
            &db,
            "r2",
            "b1",
            2025,
            1,
            150.0,
            60.0,
            90.0,
            None,
            "2025-03-01 00:00:00",
        )
        .await;
        insert_record(
            &db,
            "r3",
            "b2",
            2025,
            1,
            200.0,
            100.0,
            100.0,
            Some("春节支出"),
            "2025-02-01 00:00:00",
        )
        .await;
        insert_record(
            &db,
            "r4",
            "b1",
            2025,
            2,
            210.0,
            60.0,
            150.0,
            Some("  "),
            "2025-03-01 00:00:00",
        )
        .await;
        insert_record(
            &db,
            "r5",
            "b1",
            2025,
            3,
            300.0,
            40.0,
            260.0,
            Some("奖金"),
            "2025-04-01 00:00:00",
        )
        .await;

        // 2024 年记录用于同比；明细条数验证年份 + 在册账簿过滤。
        insert_record(
            &db,
            "p1",
            "b1",
            2024,
            12,
            110.0,
            10.0,
            100.0,
            None,
            "2025-01-01 00:00:00",
        )
        .await;
        insert_item(&db, "i1", "b1", 2025).await;
        insert_item(&db, "i2", "b2", 2025).await;
        insert_item(&db, "i3", "b1", 2024).await;
        db.execute_unprepared(
            "INSERT INTO FIN_MONTH_ITEM_RECORD (MR_ID, MR_YEAR, MR_MONTH, MR_BOOK_ID,
                 MR_TEMPLATE_ITEM_ID, MR_ITEM_VALUE, MR_IS_DELETED)
             VALUES ('i4', 2025, 1, 'b1', 'tpl', 1, 1)",
        )
        .await
        .unwrap();

        let report = AnnualReportService::build(&db, "u1", Some(2025))
            .await
            .expect("聚合失败");

        assert_eq!(report.year, 2025);
        assert_eq!(report.available_years, vec![2025, 2024]);
        assert_eq!(report.book_count, 2);
        assert_eq!(report.item_count, 2);
        assert_eq!(report.recorded_months, 3);
        assert_eq!((report.start_month, report.end_month), (Some(1), Some(3)));

        // 1 月：b1 最新 90 + b2 100 = 190；资产 150+200=350，负债 60+100=160。
        let jan = &report.months[0];
        assert_eq!(jan.month, 1);
        assert_eq!(jan.total_asset, Decimal::from(350));
        assert_eq!(jan.total_liability, Decimal::from(160));
        assert_eq!(jan.net_asset, Decimal::from(190));
        assert_eq!(report.months[2].net_asset, Decimal::from(260));

        assert_eq!(report.net_asset_start, Decimal::from(190));
        assert_eq!(report.net_asset_end, Decimal::from(260));
        assert_eq!(report.net_asset_change, Decimal::from(70));
        assert_eq!(
            report.net_asset_change_rate,
            Some(calculate_growth_rate(
                Decimal::from(260),
                Decimal::from(190)
            ))
        );

        // 同比：2025 年末 260 vs 2024 年末 100 = +160%。
        assert_eq!(report.prev_year_net_asset_end, Some(Decimal::from(100)));
        assert_eq!(report.net_asset_yoy, Some(Decimal::new(16000, 2)));

        // 相邻月份变化：2 月 -40，3 月 +110。
        let best = report.best_month.expect("应有最佳月份");
        let worst = report.worst_month.expect("应有最差月份");
        assert_eq!((best.month, best.net_asset_change), (3, Decimal::from(110)));
        assert_eq!(
            (worst.month, worst.net_asset_change),
            (2, Decimal::from(-40))
        );

        // 备注：空白备注忽略，按月份 + 账簿名排序。
        assert_eq!(report.notes.len(), 2);
        assert_eq!(
            (report.notes[0].month, report.notes[0].book_name.as_str()),
            (1, "旅行账本")
        );
        assert_eq!(
            (report.notes[1].month, report.notes[1].note.as_str()),
            (3, "奖金")
        );

        // 账簿拆分按年末净资产降序。
        assert_eq!(report.books.len(), 2);
        assert_eq!(
            (
                report.books[0].book_name.as_str(),
                report.books[0].net_asset_end
            ),
            ("家庭总账", Decimal::from(260))
        );
        assert_eq!(report.books[0].recorded_months, 3);
        assert_eq!(
            (
                report.books[1].book_name.as_str(),
                report.books[1].net_asset_end
            ),
            ("旅行账本", Decimal::from(100))
        );
    }

    #[tokio::test]
    async fn empty_year_returns_empty_report_without_error() {
        let db = setup_db().await;
        insert_book(&db, "b1", "u1", "家庭总账").await;
        insert_record(
            &db,
            "r1",
            "b1",
            2025,
            1,
            150.0,
            60.0,
            90.0,
            None,
            "2025-02-01 00:00:00",
        )
        .await;

        let report = AnnualReportService::build(&db, "u1", Some(2020))
            .await
            .expect("空年份不应报错");
        assert_eq!(report.year, 2020);
        assert_eq!(report.available_years, vec![2025]);
        assert_eq!(report.recorded_months, 0);
        assert!(report.months.is_empty());
        assert!(report.notes.is_empty());
        assert!(report.books.is_empty());
        assert_eq!(report.start_month, None);
        assert_eq!(report.prev_year_net_asset_end, None);
        assert_eq!(report.net_asset_yoy, None);
    }

    #[tokio::test]
    async fn no_records_returns_empty_report_for_requested_or_current_year() {
        let db = setup_db().await;
        insert_book(&db, "b1", "u1", "空账本").await;

        let report = AnnualReportService::build(&db, "u1", None)
            .await
            .expect("无数据不应报错");
        assert!(report.available_years.is_empty());
        assert!(report.months.is_empty());
        assert_eq!(report.book_count, 1);
        assert_eq!(report.year, Local::now().year());
    }

    #[tokio::test]
    async fn other_users_records_are_not_included() {
        let db = setup_db().await;
        insert_book(&db, "b1", "u1", "我的账本").await;
        insert_book(&db, "b9", "u2", "他人账本").await;
        insert_record(
            &db,
            "r1",
            "b1",
            2025,
            1,
            100.0,
            0.0,
            100.0,
            None,
            "2025-02-01 00:00:00",
        )
        .await;
        db.execute_unprepared(
            "INSERT INTO FIN_MONTH_RECORD (MR_ID, MR_USER_ID, MR_BOOK_ID, MR_YEAR, MR_MONTH,
                 MR_TOTAL_ASSET, MR_TOTAL_LIABILITY, MR_NET_ASSET, MR_MONTH_ON_MONTH,
                 MR_YEAR_ON_YEAR, MR_UPDATE_TIME)
             VALUES ('r9', 'u2', 'b9', 2025, 1, 999, 0, 999, 0, 0, '2025-02-01 00:00:00')",
        )
        .await
        .unwrap();

        let report = AnnualReportService::build(&db, "u1", Some(2025))
            .await
            .expect("聚合失败");
        assert_eq!(report.months[0].net_asset, Decimal::from(100));
        assert_eq!(report.book_count, 1);
    }
}
