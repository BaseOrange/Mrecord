//! 账簿访问控制（MR-06 共享）
//!
//! 统一收口「当前用户对某账簿能做什么」的判断，替代各 handler 里重复的
//! `FIN_BOOK.MR_USER_ID = current` 校验：
//!
//! - 所有者（`FIN_BOOK.MR_USER_ID`）拥有全部权限；
//! - 成员按 `FIN_BOOK_MEMBER.MR_ROLE` 获得 editor / viewer 权限；
//! - `pending` 邀请不授予任何权限。
//!
//! 角色能力从低到高：viewer < editor < owner。读取要求 viewer，写入要求 editor，
//! 改名/删除/成员管理要求 owner。

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::{
    common::res_code::ResCode,
    entity::{
        fin_book::{self, Column as BookCol, Entity as BookEntity},
        fin_book_member::{Column as MemberCol, Entity as MemberEntity},
    },
    error::AppError,
};

/// 成员状态：已加入。
pub const STATUS_ACTIVE: &str = "active";
/// 成员状态：已邀请待确认。
pub const STATUS_PENDING: &str = "pending";
/// 角色：所有者。
pub const ROLE_OWNER: &str = "owner";
/// 角色：可编辑。
pub const ROLE_EDITOR: &str = "editor";
/// 角色：只读。
pub const ROLE_VIEWER: &str = "viewer";

/// 账簿角色及其能力等级。
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BookRole {
    /// 只读
    Viewer,
    /// 可编辑数据（模板、月度记录、导入、导出）
    Editor,
    /// 所有者（改名、删除、成员管理）
    Owner,
}

impl BookRole {
    /// 解析角色字符串；未知值按 viewer 处理（数据库脏数据不放大权限）。
    pub fn parse(value: &str) -> Self {
        match value {
            ROLE_OWNER => Self::Owner,
            ROLE_EDITOR => Self::Editor,
            _ => Self::Viewer,
        }
    }

    /// 能力等级，用于比较。
    fn rank(self) -> u8 {
        match self {
            Self::Viewer => 1,
            Self::Editor => 2,
            Self::Owner => 3,
        }
    }

    /// 是否可管理账簿本身（改名、删除、成员）。
    pub fn can_manage(self) -> bool {
        self == Self::Owner
    }
}

/// 校验用户对账簿至少有 `required` 能力，返回账簿与角色。
///
/// - 账簿不存在/已删除 → `FinBookNotFound`
/// - 非成员/角色不足 → `NoPermission`
pub async fn check_book_access<C>(
    db: &C,
    book_id: &str,
    user_id: &str,
    required: BookRole,
) -> Result<(fin_book::Model, BookRole), AppError>
where
    C: ConnectionTrait,
{
    let book = BookEntity::find_by_id(book_id.to_string())
        .filter(BookCol::IsDeleted.eq(0))
        .one(db)
        .await?
        .ok_or(AppError::ResCode(ResCode::FinBookNotFound))?;

    let role = if book.user_id == user_id {
        BookRole::Owner
    } else {
        let member = MemberEntity::find()
            .filter(MemberCol::BookId.eq(book_id))
            .filter(MemberCol::UserId.eq(user_id))
            .filter(MemberCol::Status.eq(STATUS_ACTIVE))
            .one(db)
            .await?;
        match member {
            Some(m) => BookRole::parse(&m.role),
            // 不暴露账簿是否存在：非成员一律按「不存在」处理，避免枚举 bookId。
            None => return Err(AppError::ResCode(ResCode::FinBookNotFound)),
        }
    };

    if role.rank() < required.rank() {
        return Err(AppError::Business {
            code: ResCode::NoPermission.code().to_string(),
            message: "当前角色无权执行该操作".to_string(),
        });
    }
    Ok((book, role))
}

/// 当前用户可见的全部账簿 ID：自己拥有的 + 已加入共享的。
pub async fn accessible_book_ids<C>(db: &C, user_id: &str) -> Result<Vec<String>, AppError>
where
    C: ConnectionTrait,
{
    let owned = BookEntity::find()
        .filter(BookCol::UserId.eq(user_id))
        .filter(BookCol::IsDeleted.eq(0))
        .all(db)
        .await?;
    let mut ids: Vec<String> = owned.into_iter().map(|b| b.id).collect();

    let member_rows = MemberEntity::find()
        .filter(MemberCol::UserId.eq(user_id))
        .filter(MemberCol::Status.eq(STATUS_ACTIVE))
        .all(db)
        .await?;
    for row in member_rows {
        if !ids.contains(&row.book_id) {
            ids.push(row.book_id);
        }
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    //! 角色矩阵测试：owner / editor / viewer / pending / 非成员 的读写与管理边界。
    //!
    //! 对应 MR-06 验收：viewer 接口层不可写、editor 不能删账簿/管成员、非成员无权限。

    use sea_orm::{ConnectionTrait, Database, DatabaseConnection};

    use super::*;

    async fn setup() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("连接内存库失败");
        for ddl in [
            "CREATE TABLE FIN_BOOK (
                MR_ID TEXT PRIMARY KEY, MR_USER_ID TEXT NOT NULL, MR_BOOK_NAME TEXT NOT NULL,
                MR_CREATE_BY TEXT, MR_CREATE_TIME TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                MR_UPDATE_BY TEXT, MR_UPDATE_TIME TEXT, MR_IS_DELETED INTEGER NOT NULL DEFAULT 0
            )",
            "CREATE TABLE FIN_BOOK_MEMBER (
                MR_ID TEXT PRIMARY KEY, MR_BOOK_ID TEXT NOT NULL, MR_USER_ID TEXT NOT NULL,
                MR_ROLE TEXT NOT NULL, MR_STATUS TEXT NOT NULL, MR_INVITE_TOKEN TEXT,
                MR_INVITE_TIME TEXT, MR_JOIN_TIME TEXT,
                MR_CREATE_TIME TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, MR_UPDATE_TIME TEXT
            )",
        ] {
            db.execute_unprepared(ddl).await.expect("建表失败");
        }
        for sql in [
            "INSERT INTO FIN_BOOK (MR_ID, MR_USER_ID, MR_BOOK_NAME) VALUES ('b1', 'owner', '共享账')",
            "INSERT INTO FIN_BOOK (MR_ID, MR_USER_ID, MR_BOOK_NAME) VALUES ('b2', 'owner', '私有账')",
            "INSERT INTO FIN_BOOK_MEMBER (MR_ID, MR_BOOK_ID, MR_USER_ID, MR_ROLE, MR_STATUS)
                VALUES ('m1', 'b1', 'owner', 'owner', 'active')",
            "INSERT INTO FIN_BOOK_MEMBER (MR_ID, MR_BOOK_ID, MR_USER_ID, MR_ROLE, MR_STATUS)
                VALUES ('m2', 'b1', 'editor', 'editor', 'active')",
            "INSERT INTO FIN_BOOK_MEMBER (MR_ID, MR_BOOK_ID, MR_USER_ID, MR_ROLE, MR_STATUS)
                VALUES ('m3', 'b1', 'viewer', 'viewer', 'active')",
            "INSERT INTO FIN_BOOK_MEMBER (MR_ID, MR_BOOK_ID, MR_USER_ID, MR_ROLE, MR_STATUS)
                VALUES ('m4', 'b1', 'pending', 'editor', 'pending')",
        ] {
            db.execute_unprepared(sql).await.expect("插入测试数据失败");
        }
        db
    }

    #[tokio::test]
    async fn role_matrix_enforced() {
        let db = setup().await;

        for required in [BookRole::Viewer, BookRole::Editor, BookRole::Owner] {
            assert!(
                check_book_access(&db, "b1", "owner", required)
                    .await
                    .is_ok()
            );
        }
        // editor：可编辑、不可管理。
        assert!(
            check_book_access(&db, "b1", "editor", BookRole::Viewer)
                .await
                .is_ok()
        );
        assert!(
            check_book_access(&db, "b1", "editor", BookRole::Editor)
                .await
                .is_ok()
        );
        assert!(
            check_book_access(&db, "b1", "editor", BookRole::Owner)
                .await
                .is_err()
        );
        // viewer：只读。
        assert!(
            check_book_access(&db, "b1", "viewer", BookRole::Viewer)
                .await
                .is_ok()
        );
        assert!(
            check_book_access(&db, "b1", "viewer", BookRole::Editor)
                .await
                .is_err()
        );
        // pending 与非成员：无任何权限。
        assert!(
            check_book_access(&db, "b1", "pending", BookRole::Viewer)
                .await
                .is_err()
        );
        assert!(
            check_book_access(&db, "b1", "stranger", BookRole::Viewer)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn deleted_book_is_not_found() {
        let db = setup().await;
        db.execute_unprepared("UPDATE FIN_BOOK SET MR_IS_DELETED = 1 WHERE MR_ID = 'b2'")
            .await
            .unwrap();

        let err = check_book_access(&db, "b2", "owner", BookRole::Viewer)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            AppError::ResCode(crate::common::res_code::ResCode::FinBookNotFound)
        ));
        assert!(
            !accessible_book_ids(&db, "owner")
                .await
                .unwrap()
                .contains(&"b2".to_string())
        );
    }

    #[tokio::test]
    async fn accessible_books_include_shared_and_owned() {
        let db = setup().await;

        let owner_ids = accessible_book_ids(&db, "owner").await.unwrap();
        assert!(owner_ids.contains(&"b1".to_string()));
        assert!(owner_ids.contains(&"b2".to_string()));

        let editor_ids = accessible_book_ids(&db, "editor").await.unwrap();
        assert_eq!(editor_ids, vec!["b1".to_string()]);

        assert!(
            accessible_book_ids(&db, "pending")
                .await
                .unwrap()
                .is_empty()
        );
    }
}
