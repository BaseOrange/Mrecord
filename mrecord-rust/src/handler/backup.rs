//! 数据库全量备份与恢复接口（MR-03）
//!
//! 全部为管理员接口：备份文件包含所有用户数据、密码哈希与系统密钥，普通用户不可见。
//! 对应前端 `AdminBackupPage.vue`。

use std::path::PathBuf;

use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderValue, Response, header},
};
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    AppState,
    common::{res_code::ResCode, result::ApiResponse, user_context::AdminUser},
    db,
    error::AppError,
    migration,
    service::backup::{self, BackupFileInfo},
};

/// 备份列表响应。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupListResponse {
    pub database_path: String,
    pub database_size: u64,
    pub schema_version: i64,
    pub backup_dir: String,
    pub retention: usize,
    pub files: Vec<BackupFileInfo>,
}

/// 下载请求：不传 filename 时生成当前库的实时快照，传 filename 时下载已有备份。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadBackupDto {
    pub filename: Option<String>,
}

/// 恢复请求的响应：文件已落位，重启后生效。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupResponse {
    pub schema_version: i64,
    pub pre_restore_file: String,
    pub restart_required: bool,
    pub message: String,
}

/// 业务参数错误。
fn invalid(message: impl Into<String>) -> AppError {
    AppError::Business {
        code: ResCode::ParamError.code().to_string(),
        message: message.into(),
    }
}

/// 列出备份文件与当前数据库信息。
pub async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<BackupListResponse>>, AppError> {
    let files = backup::list_backup_files()
        .await
        .map_err(AppError::Internal)?;
    let db_path = db::database_path();
    let database_size = fs::metadata(&db_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    let schema_version = migration::read_version(&state.db)
        .await?
        .unwrap_or(migration::BASELINE_VERSION);

    Ok(Json(ApiResponse::success(BackupListResponse {
        database_path: db_path.display().to_string(),
        database_size,
        schema_version,
        backup_dir: backup::backup_dir().display().to_string(),
        retention: backup::retention(),
        files,
    })))
}

/// 下载当前数据库快照，或下载指定备份文件。
pub async fn download(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(params): Json<DownloadBackupDto>,
) -> Result<Response<axum::body::Body>, AppError> {
    let (path, filename, temporary) = match params.filename {
        Some(filename) => {
            let path = backup::resolve_backup_file(&filename).map_err(invalid)?;
            (path, filename, false)
        }
        None => {
            let path = backup::create_temp_snapshot(&state.db)
                .await
                .map_err(AppError::Internal)?;
            (path, backup::suggested_filename(), true)
        }
    };

    let bytes = fs::read(&path)
        .await
        .map_err(|err| AppError::Internal(anyhow::anyhow!("读取备份文件失败: {err}")))?;
    if temporary {
        let _ = fs::remove_file(&path).await;
    }

    let content_length = bytes.len();
    let mut response = Response::new(axum::body::Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&content_length.to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    let disposition = format!("attachment; filename=\"{filename}\"");
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition)
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    Ok(response)
}

/// 上传备份并校验，校验通过后写入待恢复文件，重启生效。
pub async fn restore(
    _admin: AdminUser,
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<ApiResponse<RestoreBackupResponse>>, AppError> {
    if body.is_empty() {
        return Err(invalid("请选择要恢复的备份文件"));
    }

    let staged: PathBuf = backup::stage_restore_upload(&body)
        .await
        .map_err(AppError::Internal)?;

    let schema_version = match backup::validate_backup_file(&staged).await {
        Ok(version) => version,
        Err(reason) => {
            backup::discard_staged(&staged).await;
            return Err(invalid(reason));
        }
    };

    // 覆盖前再自动备份一次当前库，给管理员留后悔药。
    let pre_restore = match backup::create_backup(&state.db, "pre-restore").await {
        Ok(path) => path,
        Err(err) => {
            backup::discard_staged(&staged).await;
            return Err(AppError::Internal(err));
        }
    };

    if let Err(err) = backup::commit_staged_restore(&staged).await {
        backup::discard_staged(&staged).await;
        return Err(AppError::Internal(err));
    }

    let pre_restore_file = pre_restore
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pre-restore.db")
        .to_string();
    tracing::warn!(
        schema_version,
        pre_restore = %pre_restore.display(),
        "管理员上传了数据库备份，等待重启恢复"
    );

    Ok(Json(ApiResponse::success(RestoreBackupResponse {
        schema_version,
        pre_restore_file,
        restart_required: true,
        message: "备份校验通过，重启应用后生效".to_string(),
    })))
}
