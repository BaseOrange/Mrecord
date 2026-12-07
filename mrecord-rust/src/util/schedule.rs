//! 定时任务调度工具
//!
//! Java 端依赖 Spring 的 `@Scheduled(cron = ...)`，由框架的 `TaskScheduler` 自动触发；
//! Rust 端没有调度框架，定时任务（月度提醒、注销清理）需自行计算下一次触发时间并
//! `tokio::time::sleep`。本模块统一提供「每天本地时间固定时刻触发一次」的等待时长计算，
//! 供所有日级定时任务复用，等价于 Java 的 `@Scheduled(cron = "0 m H * * ?")`。
//!
//! 实现分两层：公开函数取 `Local::now()`，内部 `*_from` 版本接受任意时区与时刻。
//! 拆出后者是为了让测试注入固定时间——直接用真实时钟断言「下一次触发时刻」会被
//! 运行时的时区与当前时刻影响（例如 UTC 00:00–08:08 之间跑 CI 会得到不同结果）。

use std::time::Duration;

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, TimeZone};

/// 计算距离下一次每天 `hour:minute`（本地时间）触发的等待时长。
///
/// 若今天该时刻尚未到达，则等到今天；否则等到明天同一时刻。
/// 用于替代 Java `@Scheduled(cron = "0 {minute} {hour} * * ?")`。
///
/// # Panics
/// 仅当传入非法时分（如 25:61）时 panic，调用方均使用编译期常量。
pub fn duration_until_daily(hour: u32, minute: u32) -> Duration {
    duration_until_daily_from(Local::now(), hour, minute)
}

/// `duration_until_daily` 的实现：以 `now` 为基准计算，时区取自 `now`。
fn duration_until_daily_from<Tz: TimeZone + Clone>(
    now: DateTime<Tz>,
    hour: u32,
    minute: u32,
) -> Duration {
    let run_time = NaiveTime::from_hms_opt(hour, minute, 0).expect("固定时间合法");
    let tz = now.timezone();
    let today_run = tz
        .from_local_datetime(&now.date_naive().and_time(run_time))
        .single();

    let next_run = match today_run.filter(|t| *t > now) {
        Some(t) => t,
        None => {
            let tomorrow = now.date_naive().succ_opt().expect("日期递增合法");
            tz.from_local_datetime(&tomorrow.and_time(run_time))
                .single()
                .unwrap_or_else(|| now.clone() + chrono::Duration::days(1))
        }
    };

    (next_run - now)
        .to_std()
        .unwrap_or_else(|_| Duration::from_secs(60))
}

/// 计算距离下一次每年 `month` 月 `day` 日 `hour:minute`（本地时间）触发的等待时长。
///
/// 若今年该日期该时刻尚未到达，则等到今年；否则等到明年同一日期时刻。
/// 用于年度级定时任务，等价于 Java `@Scheduled(cron = "0 {minute} {hour} {day} {month} ?")`。
///
/// # Panics
/// 仅当传入非法月日/时分（如 13 月 32 日 25:61）时 panic，调用方均使用编译期常量。
/// 注意 `2 月 29 日` 这类并非每年都存在的日期，在非闰年会 panic——当前调用方固定用
/// 1 月 1 日，不受影响；若将来要支持此类日期，需先改为「跳到下一个存在的年份」。
pub fn duration_until_yearly(month: u32, day: u32, hour: u32, minute: u32) -> Duration {
    duration_until_yearly_from(Local::now(), month, day, hour, minute)
}

/// `duration_until_yearly` 的实现：以 `now` 为基准计算，时区取自 `now`。
fn duration_until_yearly_from<Tz: TimeZone + Clone>(
    now: DateTime<Tz>,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
) -> Duration {
    let run_time = NaiveTime::from_hms_opt(hour, minute, 0).expect("固定时间合法");
    let tz = now.timezone();

    let this_year_date = NaiveDate::from_ymd_opt(now.year(), month, day).expect("固定日期合法");
    let this_year_run = tz
        .from_local_datetime(&this_year_date.and_time(run_time))
        .single();

    let next_run = match this_year_run.filter(|t| *t > now) {
        Some(t) => t,
        None => {
            let next_date =
                NaiveDate::from_ymd_opt(now.year() + 1, month, day).expect("固定日期合法");
            tz.from_local_datetime(&next_date.and_time(run_time))
                .single()
                .unwrap_or_else(|| now.clone() + chrono::Duration::days(365))
        }
    };

    (next_run - now)
        .to_std()
        .unwrap_or_else(|_| Duration::from_secs(60))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    /// 构造固定的 UTC 时刻：测试不依赖真实时钟，也不受运行环境时区影响。
    fn utc(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, minute, 0)
            .unwrap()
    }

    /// 两个时刻之间的时长，用于写精确断言（不需要容差）。
    fn span(from: DateTime<Utc>, to: DateTime<Utc>) -> Duration {
        (to - from).to_std().unwrap()
    }

    // ==================== duration_until_daily ====================

    #[test]
    fn daily_before_run_time_waits_same_day() {
        let now = utc(2026, 3, 15, 7, 0);
        assert_eq!(
            duration_until_daily_from(now, 8, 8),
            span(now, utc(2026, 3, 15, 8, 8))
        );
    }

    #[test]
    fn daily_after_run_time_waits_next_day() {
        let now = utc(2026, 3, 15, 9, 0);
        assert_eq!(
            duration_until_daily_from(now, 8, 8),
            span(now, utc(2026, 3, 16, 8, 8))
        );
    }

    #[test]
    fn daily_exactly_at_run_time_waits_next_day() {
        // 比较用的是严格大于：恰好落在触发时刻时顺延到次日，避免 0 秒等待导致空转
        let now = utc(2026, 3, 15, 8, 8);
        assert_eq!(
            duration_until_daily_from(now, 8, 8),
            span(now, utc(2026, 3, 16, 8, 8))
        );
    }

    #[test]
    fn daily_wraps_across_year_boundary() {
        let now = utc(2026, 12, 31, 23, 0);
        assert_eq!(
            duration_until_daily_from(now, 0, 0),
            span(now, utc(2027, 1, 1, 0, 0))
        );
    }

    #[test]
    fn daily_with_real_clock_stays_within_one_day() {
        // 真实 Local 路径的健全性检查：只断言上下界，不对具体时刻做假设
        let wait = duration_until_daily(8, 8);
        assert!(wait.as_secs() > 0);
        assert!(wait.as_secs() <= 24 * 60 * 60);
    }

    // ==================== duration_until_yearly ====================

    #[test]
    fn yearly_before_this_year_run_waits_this_year() {
        let now = utc(2026, 1, 1, 7, 0);
        assert_eq!(
            duration_until_yearly_from(now, 1, 1, 8, 8),
            span(now, utc(2026, 1, 1, 8, 8))
        );
    }

    #[test]
    fn yearly_after_this_year_run_waits_next_year() {
        let now = utc(2026, 1, 1, 9, 0);
        assert_eq!(
            duration_until_yearly_from(now, 1, 1, 8, 8),
            span(now, utc(2027, 1, 1, 8, 8))
        );
    }

    #[test]
    fn yearly_mid_year_waits_next_jan_first() {
        // 回归用例：期望值曾误写成「今天 08:08」而不是「今年 1 月 1 日 08:08」，
        // 于是当运行时刻早于当天 08:08（CI 的 UTC 00:00–08:08）时必然失败。
        let now = utc(2026, 3, 15, 7, 0);
        assert_eq!(
            duration_until_yearly_from(now, 1, 1, 8, 8),
            span(now, utc(2027, 1, 1, 8, 8))
        );
    }

    #[test]
    fn yearly_late_december_waits_next_year_same_date() {
        let now = utc(2026, 12, 31, 9, 0);
        assert_eq!(
            duration_until_yearly_from(now, 12, 31, 8, 8),
            span(now, utc(2027, 12, 31, 8, 8))
        );
    }

    #[test]
    fn yearly_leap_day_before_run_waits_same_day() {
        // 闰年当天的 2 月 29 日可以正常取到
        let now = utc(2028, 2, 29, 7, 0);
        assert_eq!(
            duration_until_yearly_from(now, 2, 29, 8, 8),
            span(now, utc(2028, 2, 29, 8, 8))
        );
    }

    #[test]
    fn yearly_with_real_clock_stays_within_one_year() {
        // 真实 Local 路径的健全性检查：闰年最多 366 天
        let wait = duration_until_yearly(1, 1, 8, 8);
        assert!(wait.as_secs() > 0);
        assert!(wait.as_secs() <= 366 * 24 * 60 * 60);
    }
}
