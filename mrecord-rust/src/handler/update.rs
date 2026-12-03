//! 版本更新检查接口（MR-18）
//!
//! 仅管理员可调用；检查结果缓存在 `SYS_CONFIG`，管理后台据此展示是否有新版本。
//! 不自动升级，只给出 Release 链接。

use axum::{Json, extract::State};
use serde::Deserialize;

use crate::{
    AppState,
    common::{result::ApiResponse, user_context::AdminUser},
    error::AppError,
    service::update_check::{self, UpdateStatus},
};

/// 检查更新入参
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckUpdateDto {
    /// 是否忽略 24 小时缓存强制请求 GitHub
    pub force: Option<bool>,
}

/// 更新检查开关入参
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetUpdateEnabledDto {
    /// true 允许检查，false 完全关闭
    pub enabled: bool,
}

/// 查询缓存状态（不发请求）：`POST /update/status`
pub async fn status(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<UpdateStatus>>, AppError> {
    let status = update_check::status(&state.db).await?;
    Ok(Json(ApiResponse::success(status)))
}

/// 检查更新：`POST /update/check`
pub async fn check(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(params): Json<CheckUpdateDto>,
) -> Result<Json<ApiResponse<UpdateStatus>>, AppError> {
    let status = update_check::check(&state.db, params.force.unwrap_or(false)).await?;
    Ok(Json(ApiResponse::success(status)))
}

/// 修改检查开关：`POST /update/enabled`
pub async fn set_enabled(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(params): Json<SetUpdateEnabledDto>,
) -> Result<Json<ApiResponse<UpdateStatus>>, AppError> {
    let status = update_check::set_enabled(&state.db, params.enabled).await?;
    Ok(Json(ApiResponse::success(status)))
}
