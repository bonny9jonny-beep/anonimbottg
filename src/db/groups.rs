use uuid::Uuid;

use super::Db;
use crate::error::AppError;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GroupPostRow {
    pub id: i64,
    pub public_id: String,
    pub post_public_id: String,
    pub author_id: i64,
    pub author_user_id: Option<i64>,
    pub target_chat_id: i64,
    pub managed_chat_id: Option<i64>,
    pub source_chat_id: Option<i64>,
    pub source_message_id: Option<i64>,
    pub group_message_id: Option<i64>,
    pub thread_id: Option<i64>,
    pub signature_mode: String,
    pub body: Option<String>,
    pub show_alias: i64,
    pub allow_dm: i64,
    pub status: String,
    pub catalog_group_id: Option<i64>,
}

pub struct NewGroupPost<'a> {
    pub author_id: i64,
    pub target_chat_id: i64,
    pub managed_chat_id: Option<i64>,
    pub catalog_group_id: Option<i64>,
    pub source_chat_id: Option<i64>,
    pub source_message_id: Option<i64>,
    pub thread_id: Option<i64>,
    pub signature_mode: &'a str,
    pub body: Option<&'a str>,
    pub show_alias: bool,
    pub allow_dm: bool,
}

const POST_COLUMNS: &str = "id, public_id, post_public_id, author_id, author_user_id, \
                             target_chat_id, managed_chat_id, source_chat_id, source_message_id, \
                             group_message_id, thread_id, signature_mode, body, \
                             CAST(show_alias AS INTEGER) AS show_alias, \
                             CAST(allow_dm AS INTEGER) AS allow_dm, status, catalog_group_id";

#[allow(clippy::too_many_arguments)]
pub async fn create_group_post(
    db: &Db,
    author_id: i64,
    target_chat_id: i64,
    source_chat_id: Option<i64>,
    source_message_id: Option<i64>,
    thread_id: Option<i64>,
    signature_mode: &str,
    body: Option<&str>,
) -> Result<GroupPostRow, AppError> {
    insert_group_post(
        db,
        NewGroupPost {
            author_id,
            target_chat_id,
            managed_chat_id: None,
            catalog_group_id: None,
            source_chat_id,
            source_message_id,
            thread_id,
            signature_mode,
            body,
            show_alias: true,
            allow_dm: true,
        },
    )
    .await
}

pub async fn create_catalog_group_post(
    db: &Db,
    author_id: i64,
    catalog_group_id: i64,
    target_chat_id: i64,
    signature_mode: &str,
    body: &str,
) -> Result<GroupPostRow, AppError> {
    insert_group_post(
        db,
        NewGroupPost {
            author_id,
            target_chat_id,
            managed_chat_id: None,
            catalog_group_id: Some(catalog_group_id),
            source_chat_id: None,
            source_message_id: None,
            thread_id: None,
            signature_mode,
            body: Some(body),
            show_alias: true,
            allow_dm: true,
        },
    )
    .await
}

pub async fn insert_group_post(
    db: &Db,
    new_post: NewGroupPost<'_>,
) -> Result<GroupPostRow, AppError> {
    let signature_mode = normalize_signature_mode(new_post.signature_mode)?;
    let public_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO group_posts
            (public_id, post_public_id, author_id, author_user_id, target_chat_id,
             managed_chat_id, catalog_group_id, source_chat_id, source_message_id,
             thread_id, signature_mode, body, show_alias, allow_dm)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(&public_id)
    .bind(&public_id)
    .bind(new_post.author_id)
    .bind(new_post.author_id)
    .bind(new_post.target_chat_id)
    .bind(new_post.managed_chat_id)
    .bind(new_post.catalog_group_id)
    .bind(new_post.source_chat_id)
    .bind(new_post.source_message_id)
    .bind(new_post.thread_id)
    .bind(signature_mode)
    .bind(new_post.body)
    .bind(new_post.show_alias)
    .bind(new_post.allow_dm)
    .execute(db)
    .await?;

    get_by_public_id(db, &public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group post".to_owned()))
}

pub async fn get_by_public_id(db: &Db, public_id: &str) -> Result<Option<GroupPostRow>, AppError> {
    let post = sqlx::query_as::<_, GroupPostRow>(&format!(
        "SELECT {POST_COLUMNS} FROM group_posts WHERE public_id = $1"
    ))
    .bind(public_id)
    .fetch_optional(db)
    .await?;
    Ok(post)
}

pub async fn get_by_post_public_id(
    db: &Db,
    post_public_id: &str,
) -> Result<Option<GroupPostRow>, AppError> {
    let post = sqlx::query_as::<_, GroupPostRow>(&format!(
        "SELECT {POST_COLUMNS} FROM group_posts WHERE post_public_id = $1"
    ))
    .bind(post_public_id)
    .fetch_optional(db)
    .await?;
    Ok(post)
}

pub async fn get_by_message(
    db: &Db,
    target_chat_id: i64,
    group_message_id: i64,
) -> Result<Option<GroupPostRow>, AppError> {
    let post = sqlx::query_as::<_, GroupPostRow>(&format!(
        "SELECT {POST_COLUMNS} FROM group_posts
         WHERE target_chat_id = $1 AND group_message_id = $2"
    ))
    .bind(target_chat_id)
    .bind(group_message_id)
    .fetch_optional(db)
    .await?;
    Ok(post)
}

pub async fn set_signature_mode(
    db: &Db,
    id: i64,
    author_id: i64,
    signature_mode: &str,
) -> Result<(), AppError> {
    let signature_mode = normalize_signature_mode(signature_mode)?;
    let updated = sqlx::query(
        "UPDATE group_posts SET signature_mode = $1
         WHERE id = $2 AND author_id = $3 AND status = 'pending'",
    )
    .bind(signature_mode)
    .bind(id)
    .bind(author_id)
    .execute(db)
    .await?;
    require_post_update(updated.rows_affected())
}

pub async fn set_post_access(
    db: &Db,
    id: i64,
    author_id: i64,
    show_alias: bool,
    allow_dm: bool,
) -> Result<(), AppError> {
    let updated = sqlx::query(
        "UPDATE group_posts SET show_alias = $1, allow_dm = $2
         WHERE id = $3 AND author_id = $4 AND status = 'pending'",
    )
    .bind(show_alias)
    .bind(allow_dm)
    .bind(id)
    .bind(author_id)
    .execute(db)
    .await?;
    require_post_update(updated.rows_affected())
}

pub async fn mark_sent(db: &Db, id: i64, group_message_id: i64) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE group_posts SET status = 'sent', group_message_id = $1, sent_at = CURRENT_TIMESTAMP
         WHERE id = $2",
    )
    .bind(group_message_id)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn cancel(db: &Db, id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE group_posts SET status = 'cancelled' WHERE id = $1 AND status = 'pending'")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

fn normalize_signature_mode(mode: &str) -> Result<&str, AppError> {
    match mode {
        "nick" => Ok("nick"),
        "anon" | "anonymous" => Ok("anonymous"),
        _ => Err(AppError::InvalidInput(
            "signature mode must be nick or anon".to_owned(),
        )),
    }
}

fn require_post_update(rows_affected: u64) -> Result<(), AppError> {
    if rows_affected == 0 {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}
