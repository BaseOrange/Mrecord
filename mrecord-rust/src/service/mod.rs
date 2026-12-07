//! 业务服务层
//!
//! 对应 Java 中各 `@Service` 类。Rust 项目早期把业务逻辑直接写在 handler 里，
//! 但像 `SysConfigService`/`EmailService` 这类需要进程级缓存或可复用客户端的服务
//! 必须独立放在这一层，通过 [`crate::AppState`] 的 `Arc<...>` 共享。
//!
//! 当前已实现：
//! - [`sys_config::SysConfigService`] — 系统配置项服务（邮件 SMTP、站点地址、注册开关等）
//! - [`email::EmailService`] — 邮件发送服务（SMTP/SMTPS via lettre）
//! - [`monthly_reminder_task::MonthlyReminderTask`] — 月度记账提醒定时任务
//! - [`cancel_cleanup_task::CancelCleanupTask`] — 用户注销清理定时任务
//! - [`yearly_summary_task::YearlySummaryTask`] — 年度总结邮件定时任务（每年 1 月 1 日 08:08）

pub mod annual_report;
pub mod backup;
pub mod book_access;
pub mod cancel_cleanup_task;
pub mod email;
pub mod export_task;
pub mod monthly_reminder_task;
pub mod notify;
pub mod sys_config;
pub mod sys_user_operate_log;
pub mod update_check;
pub mod yearly_summary_task;
