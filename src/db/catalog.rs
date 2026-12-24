use uuid::Uuid;

use super::{Db, users::UserRow};
use crate::error::AppError;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GroupCatalogRow {
    pub id: i64,
    pub public_id: String,
    pub telegram_chat_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub invite_link: Option<String>,
    pub created_by_user_id: i64,
    pub is_active: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GroupJoinRequestRow {
    pub id: i64,
    pub public_id: String,
    pub group_id: i64,
    pub user_id: i64,
    pub status: String,
}

pub async fn register(
    db: &Db,
    creator_id: i64,
    telegram_chat_id: i64,
    title: &str,
    description: Option<&str>,
    invite_link: Option<&str>,
) -> Result<GroupCatalogRow, AppError> {
    let public_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO group_catalog
            (public_id, telegram_chat_id, title, description, invite_link, created_by_user_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&public_id)
    .bind(telegram_chat_id)
    .bind(title)
    .bind(description)
    .bind(invite_link)
    .bind(creator_id)
    .execute(db)
    .await?;
    get_by_public_id(db, &public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group".to_owned()))
}

pub async fn get_by_public_id(
    db: &Db,
    public_id: &str,
) -> Result<Option<GroupCatalogRow>, AppError> {
    let group = sqlx::query_as::<_, GroupCatalogRow>(
        "SELECT id, public_id, telegram_chat_id, title, description, invite_link,
                created_by_user_id, is_active
         FROM group_catalog WHERE public_id = $1",
    )
    .bind(public_id)
    .fetch_optional(db)
    .await?;
    Ok(group)
}

pub async fn get_by_id(db: &Db, id: i64) -> Result<Option<GroupCatalogRow>, AppError> {
    let group = sqlx::query_as::<_, GroupCatalogRow>(
        "SELECT id, public_id, telegram_chat_id, title, description, invite_link,
                created_by_user_id, is_active
         FROM group_catalog WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(group)
}

pub async fn list_active(db: &Db, query: Option<&str>) -> Result<Vec<GroupCatalogRow>, AppError> {
    let groups = if let Some(query) = query.filter(|query| !query.trim().is_empty()) {
        let pattern = format!("%{}%", query.trim());
        sqlx::query_as::<_, GroupCatalogRow>(
            "SELECT id, public_id, telegram_chat_id, title, description, invite_link,
                    created_by_user_id, is_active
             FROM group_catalog
             WHERE is_active = $1 AND (title LIKE $2 OR description LIKE $3)
             ORDER BY title LIMIT 20",
        )
        .bind(1_i64)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_all(db)
        .await?
    } else {
        sqlx::query_as::<_, GroupCatalogRow>(
            "SELECT id, public_id, telegram_chat_id, title, description, invite_link,
                    created_by_user_id, is_active
             FROM group_catalog WHERE is_active = $1 ORDER BY title LIMIT 20",
        )
        .bind(1_i64)
        .fetch_all(db)
        .await?
    };
    Ok(groups)
}

pub async fn create_request(
    db: &Db,
    group_id: i64,
    user_id: i64,
) -> Result<GroupJoinRequestRow, AppError> {
    let mut transaction = db.begin().await?;
    let existing = sqlx::query_as::<_, GroupJoinRequestRow>(
        "SELECT id, public_id, group_id, user_id, status
         FROM group_join_requests WHERE group_id = $1 AND user_id = $2",
    )
    .bind(group_id)
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let public_id = if let Some(existing) = existing {
        if existing.status == "approved" {
            return Err(AppError::Conflict("Вы уже участник этой группы".to_owned()));
        }
        if existing.status == "pending" {
            return Err(AppError::Conflict("Заявка уже отправлена".to_owned()));
        }
        sqlx::query(
            "UPDATE group_join_requests
             SET status = 'pending', reviewed_at = NULL, reviewed_by_user_id = NULL
             WHERE id = $1",
        )
        .bind(existing.id)
        .execute(&mut *transaction)
        .await?;
        existing.public_id
    } else {
        let public_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO group_join_requests (public_id, group_id, user_id)
             VALUES ($1, $2, $3)",
        )
        .bind(&public_id)
        .bind(group_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        public_id
    };

    transaction.commit().await?;
    get_request_by_public_id(db, &public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group request".to_owned()))
}

pub async fn get_request_by_public_id(
    db: &Db,
    public_id: &str,
) -> Result<Option<GroupJoinRequestRow>, AppError> {
    let request = sqlx::query_as::<_, GroupJoinRequestRow>(
        "SELECT id, public_id, group_id, user_id, status
         FROM group_join_requests WHERE public_id = $1",
    )
    .bind(public_id)
    .fetch_optional(db)
    .await?;
    Ok(request)
}

pub async fn get_request_by_id(db: &Db, id: i64) -> Result<Option<GroupJoinRequestRow>, AppError> {
    let request = sqlx::query_as::<_, GroupJoinRequestRow>(
        "SELECT id, public_id, group_id, user_id, status
         FROM group_join_requests WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(request)
}

pub async fn list_pending_for_manager(
    db: &Db,
    user_id: i64,
    is_admin: bool,
) -> Result<Vec<GroupJoinRequestRow>, AppError> {
    let requests = sqlx::query_as::<_, GroupJoinRequestRow>(
        "SELECT r.id, r.public_id, r.group_id, r.user_id, r.status
         FROM group_join_requests r
         JOIN group_catalog g ON g.id = r.group_id
         WHERE r.status = 'pending' AND ($1 = 1 OR g.created_by_user_id = $2)
         ORDER BY r.created_at",
    )
    .bind(if is_admin { 1_i64 } else { 0_i64 })
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(requests)
}

pub async fn set_request_status(
    db: &Db,
    request_id: i64,
    status: &str,
    reviewer_id: i64,
) -> Result<GroupJoinRequestRow, AppError> {
    sqlx::query(
        "UPDATE group_join_requests
         SET status = $1, reviewed_at = CURRENT_TIMESTAMP, reviewed_by_user_id = $2
         WHERE id = $3",
    )
    .bind(status)
    .bind(reviewer_id)
    .bind(request_id)
    .execute(db)
    .await?;
    get_request_by_id(db, request_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group request".to_owned()))
}

pub async fn is_approved(db: &Db, group_id: i64, user_id: i64) -> Result<bool, AppError> {
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM group_join_requests
         WHERE group_id = $1 AND user_id = $2 AND status = 'approved'",
    )
    .bind(group_id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    Ok(count > 0)
}

pub async fn approved_members(db: &Db, group_id: i64) -> Result<Vec<UserRow>, AppError> {
    let members = sqlx::query_as::<_, UserRow>(
        "SELECT u.id, u.telegram_id, u.public_id, u.nickname, u.tag, u.bio, u.active_managed_chat_id
         FROM users u
         JOIN group_join_requests r ON r.user_id = u.id
         WHERE r.group_id = $1 AND r.status = 'approved'",
    )
    .bind(group_id)
    .fetch_all(db)
    .await?;
    Ok(members)
}
