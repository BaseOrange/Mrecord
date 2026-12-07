//! 账簿共享成员 HTTP 处理函数（MR-06）
//!
//! 对应 Java: 无（共享能力仅 Rust 线实现）。
//!
//! 权限模型见 [`crate::service::book_access`]：
//! - 成员列表：所有成员可看 active 成员，owner 额外可看 pending 邀请；
//! - 邀请 / 改角色 / 移除：仅 owner；
//! - 退出共享：非 owner 成员可退出；
//! - 接受邀请：令牌必须属于当前登录用户，有效期 7 天。

use std::collections::HashMap;

use axum::{Json, extract::State};
use chrono::{Duration, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use uuid::Uuid;

use crate::{
    AppState,
    common::{res_code::ResCode, result::ApiResponse, user_context::AuthUser},
    entity::{
        fin_book::{Column as BookCol, Entity as BookEntity},
        fin_book_member::{
            ActiveModel as MemberActive, Column as MemberCol, Entity as MemberEntity,
        },
        sys_user::{Column as UserCol, Entity as UserEntity},
    },
    error::AppError,
    model::{
        book_member::{
            AcceptInviteDto, BookMemberListDto, BookMemberResponse, InviteInfoDto,
            InviteInfoResponse, InviteMemberDto, MemberTargetDto, UpdateMemberRoleDto,
        },
        mail_params::MailParams,
    },
    service::book_access::{
        BookRole, ROLE_EDITOR, ROLE_OWNER, ROLE_VIEWER, STATUS_ACTIVE, STATUS_PENDING,
        check_book_access,
    },
};

/// 邀请有效期（天）。
const INVITE_EXPIRY_DAYS: i64 = 7;

fn param_err(msg: impl Into<String>) -> AppError {
    AppError::Business {
        code: ResCode::ParamError.code().to_string(),
        message: msg.into(),
    }
}

fn format_time(t: chrono::NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M").to_string()
}

/// 角色参数校验：只允许 editor / viewer。
fn parse_assignable_role(value: &str) -> Result<&'static str, AppError> {
    match value.trim() {
        ROLE_EDITOR => Ok(ROLE_EDITOR),
        ROLE_VIEWER => Ok(ROLE_VIEWER),
        _ => Err(param_err("角色只能是 editor 或 viewer")),
    }
}

/// 成员列表：`POST /book/member/list`
pub async fn list(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<BookMemberListDto>,
) -> Result<Json<ApiResponse<Vec<BookMemberResponse>>>, AppError> {
    let book_id = params.book_id.trim();
    if book_id.is_empty() {
        return Err(param_err("账簿ID不能为空"));
    }
    let (_book, role) = check_book_access(&state.db, book_id, &user_id, BookRole::Viewer).await?;

    // owner 可看到 pending 邀请；其他成员只看 active，避免泄露邀请邮箱。
    let mut query = MemberEntity::find()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::Status.eq(STATUS_ACTIVE));
    if role.can_manage() {
        query = MemberEntity::find()
            .filter(MemberCol::BookId.eq(book_id))
            .filter(MemberCol::Status.is_in([STATUS_ACTIVE, STATUS_PENDING]));
    }
    let mut members = query.all(&state.db).await?;

    let ids: Vec<String> = members.iter().map(|m| m.user_id.clone()).collect();
    let users = if ids.is_empty() {
        Vec::new()
    } else {
        UserEntity::find()
            .filter(UserCol::Id.is_in(ids))
            .all(&state.db)
            .await?
    };
    let user_map: HashMap<String, _> = users.into_iter().map(|u| (u.id.clone(), u)).collect();

    // owner 置顶，其余按角色（editor > viewer）与加入时间排序。
    let rank = |m: &crate::entity::fin_book_member::Model| match m.role.as_str() {
        ROLE_OWNER => 0,
        ROLE_EDITOR => 1,
        _ => 2,
    };
    members.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.join_time.cmp(&b.join_time))
    });

    let result = members
        .into_iter()
        .map(|m| {
            let user = user_map.get(&m.user_id);
            BookMemberResponse {
                user_id: m.user_id.clone(),
                nickname: user
                    .map(|u| u.nickname.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "未知用户".to_string()),
                email: user.map(|u| u.email.clone()).unwrap_or_default(),
                role: m.role,
                status: m.status,
                is_self: m.user_id == user_id,
                join_time: m.join_time.map(format_time),
            }
        })
        .collect();

    Ok(Json(ApiResponse::success(result)))
}

/// 邀请成员：`POST /book/member/invite`
///
/// 仅 owner；被邀请邮箱必须已注册。重复邀请 pending 用户会刷新令牌与角色后重发邮件。
pub async fn invite(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<InviteMemberDto>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let book_id = params.book_id.trim();
    if book_id.is_empty() {
        return Err(param_err("账簿ID不能为空"));
    }
    let email = params.email.trim().to_lowercase();
    if email.is_empty() {
        return Err(param_err("邮箱不能为空"));
    }
    let role = parse_assignable_role(params.role.as_deref().unwrap_or(ROLE_VIEWER))?;

    let (book, _) = check_book_access(&state.db, book_id, &user_id, BookRole::Owner).await?;
    let invitee = UserEntity::find()
        .filter(UserCol::Email.eq(email.clone()))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("该邮箱尚未注册"))?;
    if invitee.id == user_id {
        return Err(param_err("不能邀请自己"));
    }
    if invitee.status != 0 {
        return Err(param_err("该用户账号状态异常，暂不可邀请"));
    }

    let existing = MemberEntity::find()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::UserId.eq(invitee.id.clone()))
        .one(&state.db)
        .await?;
    if let Some(row) = &existing {
        if row.status == STATUS_ACTIVE {
            return Err(param_err("该用户已是账簿成员"));
        }
    }

    let now = Utc::now().naive_utc();
    let token = Uuid::new_v4().simple().to_string();
    match existing {
        Some(row) => {
            // 重新邀请：刷新令牌、角色与时间，保留原行。
            let mut active: MemberActive = row.into();
            active.role = Set(role.to_string());
            active.status = Set(STATUS_PENDING.to_string());
            active.invite_token = Set(Some(token.clone()));
            active.invite_time = Set(Some(now));
            active.update_time = Set(Some(now));
            active.update(&state.db).await?;
        }
        None => {
            MemberActive {
                id: Set(Uuid::new_v4().simple().to_string()),
                book_id: Set(book_id.to_string()),
                user_id: Set(invitee.id.clone()),
                role: Set(role.to_string()),
                status: Set(STATUS_PENDING.to_string()),
                invite_token: Set(Some(token.clone())),
                invite_time: Set(Some(now)),
                join_time: Set(None),
                create_time: Set(now),
                update_time: Set(None),
            }
            .insert(&state.db)
            .await?;
        }
    }

    // 邮件为尽力而为：SMTP 未配置时只记日志，不影响邀请落库。
    let mut mail = MailParams::new();
    mail.to = invitee.email.clone();
    mail.user_name = invitee.nickname.clone();
    mail.user_email = invitee.email.clone();
    mail.book_name = book.book_name.clone();
    mail.inviter_name = UserEntity::find_by_id(user_id.clone())
        .one(&state.db)
        .await?
        .map(|u| u.nickname)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "账簿所有者".to_string());
    mail.invite_role = role.to_string();
    mail.invite_token = token;
    state
        .operate_log_service
        .save_log(
            &state.db,
            Some(user_id.clone()),
            "book_member_invite".to_string(),
            format!(
                "邀请 {} 加入账簿「{}」，角色 {}",
                email, book.book_name, role
            ),
            String::new(),
        )
        .await
        .ok();

    // 先落审计日志再异步发邮件：避免邮件任务占用连接池拖慢本次响应。
    let app = state.clone();
    tokio::spawn(async move {
        if let Err(e) = app
            .email_service
            .send_book_invite_email(&app.db, mail)
            .await
        {
            tracing::warn!("账簿邀请邮件发送失败（邀请已落库）: {e:?}");
        }
    });

    Ok(Json(ApiResponse::<()>::success_empty()))
}

/// 修改成员角色：`POST /book/member/updateRole`
pub async fn update_role(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<UpdateMemberRoleDto>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let book_id = params.book_id.trim();
    let target_id = params.user_id.trim();
    if book_id.is_empty() || target_id.is_empty() {
        return Err(param_err("参数不完整"));
    }
    let role = parse_assignable_role(&params.role)?;
    let (book, _) = check_book_access(&state.db, book_id, &user_id, BookRole::Owner).await?;

    let member = MemberEntity::find()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::UserId.eq(target_id.to_string()))
        .filter(MemberCol::Status.is_in([STATUS_ACTIVE, STATUS_PENDING]))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("成员不存在"))?;
    if member.role == ROLE_OWNER {
        return Err(param_err("不能修改所有者的角色"));
    }

    let mut active: MemberActive = member.into();
    active.role = Set(role.to_string());
    active.update_time = Set(Some(Utc::now().naive_utc()));
    active.update(&state.db).await?;

    state
        .operate_log_service
        .save_log(
            &state.db,
            Some(user_id.clone()),
            "book_member_update_role".to_string(),
            format!(
                "将账簿「{}」成员 {} 的角色改为 {}",
                book.book_name, target_id, role
            ),
            String::new(),
        )
        .await
        .ok();

    Ok(Json(ApiResponse::<()>::success_empty()))
}

/// 移除成员：`POST /book/member/remove`
pub async fn remove(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<MemberTargetDto>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let book_id = params.book_id.trim();
    let target_id = params.user_id.as_deref().unwrap_or("").trim();
    if book_id.is_empty() || target_id.is_empty() {
        return Err(param_err("参数不完整"));
    }
    let (book, _) = check_book_access(&state.db, book_id, &user_id, BookRole::Owner).await?;

    let member = MemberEntity::find()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::UserId.eq(target_id.to_string()))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("成员不存在"))?;
    if member.role == ROLE_OWNER {
        return Err(param_err("不能移除账簿所有者"));
    }

    MemberEntity::delete_many()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::UserId.eq(target_id.to_string()))
        .exec(&state.db)
        .await?;

    state
        .operate_log_service
        .save_log(
            &state.db,
            Some(user_id.clone()),
            "book_member_remove".to_string(),
            format!("将成员 {} 移出账簿「{}」", target_id, book.book_name),
            String::new(),
        )
        .await
        .ok();

    Ok(Json(ApiResponse::<()>::success_empty()))
}

/// 退出共享：`POST /book/member/leave`
pub async fn leave(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<MemberTargetDto>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let book_id = params.book_id.trim();
    if book_id.is_empty() {
        return Err(param_err("账簿ID不能为空"));
    }
    let (book, role) = check_book_access(&state.db, book_id, &user_id, BookRole::Viewer).await?;
    if role.can_manage() {
        return Err(param_err("所有者不能退出自己的账簿"));
    }

    MemberEntity::delete_many()
        .filter(MemberCol::BookId.eq(book_id))
        .filter(MemberCol::UserId.eq(user_id.clone()))
        .exec(&state.db)
        .await?;

    state
        .operate_log_service
        .save_log(
            &state.db,
            Some(user_id.clone()),
            "book_member_leave".to_string(),
            format!("退出共享账簿「{}」", book.book_name),
            String::new(),
        )
        .await
        .ok();

    Ok(Json(ApiResponse::<()>::success_empty()))
}

/// 邀请信息：`POST /book/member/inviteInfo`
///
/// 供邀请接受页展示账簿/邀请人/角色；只允许被邀请人本人查看。
pub async fn invite_info(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<InviteInfoDto>,
) -> Result<Json<ApiResponse<InviteInfoResponse>>, AppError> {
    let token = params.token.trim();
    if token.is_empty() {
        return Err(param_err("邀请令牌不能为空"));
    }
    let member = MemberEntity::find()
        .filter(MemberCol::InviteToken.eq(token))
        .filter(MemberCol::Status.eq(STATUS_PENDING))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("邀请不存在或已失效"))?;
    check_invite_valid(&member)?;
    let book = BookEntity::find_by_id(member.book_id.clone())
        .filter(BookCol::IsDeleted.eq(0))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("账簿不存在或已删除"))?;
    let owner_name = UserEntity::find_by_id(book.user_id.clone())
        .one(&state.db)
        .await?
        .map(|u| u.nickname)
        .unwrap_or_else(|| "账簿所有者".to_string());

    Ok(Json(ApiResponse::success(InviteInfoResponse {
        book_id: book.id,
        book_name: book.book_name,
        owner_name,
        role: member.role,
        is_invitee: member.user_id == user_id,
    })))
}

/// 接受邀请：`POST /book/member/accept`
pub async fn accept(
    AuthUser(user_id): AuthUser,
    State(state): State<AppState>,
    Json(params): Json<AcceptInviteDto>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let token = params.token.trim();
    if token.is_empty() {
        return Err(param_err("邀请令牌不能为空"));
    }
    let member = MemberEntity::find()
        .filter(MemberCol::InviteToken.eq(token))
        .filter(MemberCol::Status.eq(STATUS_PENDING))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("邀请不存在或已失效"))?;
    check_invite_valid(&member)?;
    if member.user_id != user_id {
        return Err(AppError::Business {
            code: ResCode::NoPermission.code().to_string(),
            message: "该邀请不属于当前登录账号".to_string(),
        });
    }

    let book = BookEntity::find_by_id(member.book_id.clone())
        .filter(BookCol::IsDeleted.eq(0))
        .one(&state.db)
        .await?
        .ok_or_else(|| param_err("账簿不存在或已删除"))?;

    let now = Utc::now().naive_utc();
    let mut active: MemberActive = member.into();
    active.status = Set(STATUS_ACTIVE.to_string());
    active.join_time = Set(Some(now));
    active.invite_token = Set(None);
    active.invite_time = Set(None);
    active.update_time = Set(Some(now));
    active.update(&state.db).await?;

    state
        .operate_log_service
        .save_log(
            &state.db,
            Some(user_id.clone()),
            "book_member_accept".to_string(),
            format!("接受邀请加入账簿「{}」", book.book_name),
            String::new(),
        )
        .await
        .ok();

    Ok(Json(ApiResponse::success(book.id)))
}

/// 校验邀请是否在有效期内。
fn check_invite_valid(member: &crate::entity::fin_book_member::Model) -> Result<(), AppError> {
    let Some(invite_time) = member.invite_time else {
        return Err(param_err("邀请不存在或已失效"));
    };
    if Utc::now().naive_utc() - invite_time > Duration::days(INVITE_EXPIRY_DAYS) {
        return Err(param_err("邀请已过期，请联系账簿所有者重新邀请"));
    }
    Ok(())
}
