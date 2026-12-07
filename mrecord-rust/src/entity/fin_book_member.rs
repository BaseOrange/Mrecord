//! 账簿成员实体（MR-06 共享）
//!
//! 数据库表: `FIN_BOOK_MEMBER`
//!
//! 一行代表「某用户对某账簿的成员关系」：`owner` / `editor` / `viewer`，
//! 状态为 `active`（已加入）或 `pending`（已邀请待确认）。账簿所有者同时保留
//! `FIN_BOOK.MR_USER_ID` 作为兼容字段，成员表在创建/迁移时回填 owner 行。

use chrono::NaiveDateTime;
use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "FIN_BOOK_MEMBER")]
pub struct Model {
    /// 主键
    #[sea_orm(primary_key, auto_increment = false, column_name = "MR_ID")]
    pub id: String,
    /// 账簿ID
    #[sea_orm(column_name = "MR_BOOK_ID")]
    pub book_id: String,
    /// 成员用户ID
    #[sea_orm(column_name = "MR_USER_ID")]
    pub user_id: String,
    /// 角色：owner / editor / viewer
    #[sea_orm(column_name = "MR_ROLE")]
    pub role: String,
    /// 状态：active / pending
    #[sea_orm(column_name = "MR_STATUS")]
    pub status: String,
    /// 邀请令牌（仅 pending 有值）
    #[sea_orm(column_name = "MR_INVITE_TOKEN")]
    pub invite_token: Option<String>,
    /// 邀请时间
    #[sea_orm(column_name = "MR_INVITE_TIME")]
    pub invite_time: Option<NaiveDateTime>,
    /// 加入时间
    #[sea_orm(column_name = "MR_JOIN_TIME")]
    pub join_time: Option<NaiveDateTime>,
    /// 创建时间
    #[sea_orm(column_name = "MR_CREATE_TIME")]
    pub create_time: NaiveDateTime,
    /// 更新时间
    #[sea_orm(column_name = "MR_UPDATE_TIME")]
    pub update_time: Option<NaiveDateTime>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
