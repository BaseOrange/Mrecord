//! 账簿成员请求/响应 DTO（MR-06 共享）
//!
//! 对应 Java: 无（共享能力仅 Rust 线实现）。
//! 所有接口均为 POST，字段使用 camelCase，与项目其他 DTO 一致。

use serde::{Deserialize, Serialize};

/// 仅携带账簿 ID 的请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookMemberListDto {
    /// 账簿ID
    pub book_id: String,
}

/// 邀请成员请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteMemberDto {
    /// 账簿ID
    pub book_id: String,
    /// 被邀请人注册邮箱
    pub email: String,
    /// 角色：editor（可编辑）或 viewer（只读），默认 viewer
    pub role: Option<String>,
}

/// 修改成员角色请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberRoleDto {
    /// 账簿ID
    pub book_id: String,
    /// 成员用户ID
    pub user_id: String,
    /// 新角色：editor / viewer
    pub role: String,
}

/// 移除成员 / 退出共享请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberTargetDto {
    /// 账簿ID
    pub book_id: String,
    /// 目标用户ID；`remove` 必填，`leave` 忽略
    pub user_id: Option<String>,
}

/// 接受邀请请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptInviteDto {
    /// 邀请令牌
    pub token: String,
}

/// 邀请信息查询请求。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteInfoDto {
    /// 邀请令牌
    pub token: String,
}

/// 成员列表项。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookMemberResponse {
    /// 用户ID
    pub user_id: String,
    /// 昵称
    pub nickname: String,
    /// 邮箱
    pub email: String,
    /// 角色：owner / editor / viewer
    pub role: String,
    /// 状态：active / pending
    pub status: String,
    /// 是否当前登录用户
    pub is_self: bool,
    /// 加入时间
    pub join_time: Option<String>,
}

/// 邀请信息响应（邀请接受页展示）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteInfoResponse {
    /// 账簿ID
    pub book_id: String,
    /// 账簿名称
    pub book_name: String,
    /// 所有者昵称
    pub owner_name: String,
    /// 邀请角色
    pub role: String,
    /// 当前登录用户是否就是被邀请人
    pub is_invitee: bool,
}
