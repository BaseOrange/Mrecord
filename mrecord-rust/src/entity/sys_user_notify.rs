//! 用户通知渠道配置实体
//!
//! MR-04：每个用户一行，`MR_CONFIG` 保存通知渠道 JSON。独立建表而不是往
//! `SYS_USER` 加列，避免影响登录/管理查询与 Java 冻结版的实体映射。
//!
//! 数据库表: `SYS_USER_NOTIFY`

use chrono::NaiveDateTime;
use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "SYS_USER_NOTIFY")]
pub struct Model {
    /// 用户主键
    #[sea_orm(primary_key, auto_increment = false, column_name = "MR_USER_ID")]
    pub user_id: String,
    /// 通知渠道配置 JSON
    #[sea_orm(column_name = "MR_CONFIG")]
    pub config: String,
    /// 更新时间
    #[sea_orm(column_name = "MR_UPDATE_TIME")]
    pub update_time: Option<NaiveDateTime>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
