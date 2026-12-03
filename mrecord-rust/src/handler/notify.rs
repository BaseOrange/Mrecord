//! 用户通知渠道接口（MR-04）
//!
//! 对应前端 `api/modules/notify.ts`：
//! - `POST /user/notify/query` 查询（敏感字段脱敏）
//! - `POST /user/notify/save` 保存（`******` 表示沿用旧值）
//! - `POST /user/notify/test` 向所有已启用渠道发测试消息
//!
//! 对应 Java: 暂无（Java 冻结在 v2.2.x）。

use axum::Json;
use axum::extract::State;

use crate::AppState;
use crate::common::res_code::ResCode;
use crate::common::result::ApiResponse;
use crate::common::user_context::AuthUser;
use crate::error::AppError;
use crate::model::notify::{NotifyConfig, NotifyTestResult};
use crate::service::notify;

/// 查询当前用户的通知配置（密钥字段脱敏）。
pub async fn query(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<NotifyConfig>>, AppError> {
    let config = notify::load_config(&state.db, &user_id).await;
    Ok(Json(ApiResponse::success(notify::masked(&config))))
}

/// 保存通知配置。
pub async fn save(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(incoming): Json<NotifyConfig>,
) -> Result<Json<ApiResponse<NotifyConfig>>, AppError> {
    let existing = notify::load_config(&state.db, &user_id).await;
    let merged = notify::merge_masked(&incoming, &existing);
    notify::validate_config(&merged).map_err(|message| {
        tracing::warn!(user_id = %user_id, error = %message, "保存通知配置校验失败");
        AppError::Business {
            code: ResCode::ParamError.code().to_string(),
            message,
        }
    })?;
    notify::save_config(&state.db, &user_id, &merged)
        .await
        .map_err(AppError::from)?;
    Ok(Json(ApiResponse::success(notify::masked(&merged))))
}

/// 向所有已启用渠道发送测试消息。
pub async fn test(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<NotifyTestResult>>>, AppError> {
    let results = notify::test_user(&state.db, &user_id).await;
    for result in &results {
        tracing::info!(
            user_id = %user_id,
            channel = %result.channel,
            ok = result.ok,
            "通知渠道测试完成"
        );
    }
    Ok(Json(ApiResponse::success(results)))
}
