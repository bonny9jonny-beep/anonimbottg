use uuid::Uuid;

use super::Db;
use crate::error::AppError;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ManagedChatRow {
    pub id: i64,
    pub public_id: String,
    pub chat_id: i64,
    pub chat_type: String,
    pub title: String,
    pub owner_user_id: i64,
    pub default_thread_id: Option<i64>,
    pub default_mode: String,
    pub allow_post_dm: i64,
    pub is_active: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ManagedChatAccessRow {
    #[sqlx(flatten)]
    pub chat: ManagedChatRow,
    pub role: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChatJoinInviteRow {
    pub token: String,
    pub chat_ref_id: i64,
    pub created_by_user_id: i64,
    pub used_by_user_id: Option<i64>,
    pub status: String,
}

const CHAT_COLUMNS: &str = "id, public_id, chat_id, chat_type, title, owner_user_id, \
                            default_thread_id, default_mode, \
                            CAST(allow_post_dm AS INTEGER) AS allow_post_dm, \
                            CAST(is_active AS INTEGER) AS is_active";

pub async fn register_or_update(
    db: &Db,
    owner_id: i64,
    telegram_chat_id: i64,
    chat_type: &str,
    title: &str,
) -> Result<ManagedChatRow, AppError> {
    if !matches!(chat_type, "group" | "supergroup" | "channel") {
        return Err(AppError::InvalidInput("unsupported chat type".to_owned()));
    }
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::InvalidInput("chat title is required".to_owned()));
    }

    let mut transaction = db.begin().await?;
    let existing = sqlx::query_as::<_, ManagedChatRow>(
        "SELECT id, public_id, chat_id, chat_type, title, owner_user_id, default_thread_id, \
                default_mode, CAST(allow_post_dm AS INTEGER) AS allow_post_dm, \
                CAST(is_active AS INTEGER) AS is_active \
         FROM managed_chats WHERE chat_id = $1",
    )
    .bind(telegram_chat_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let chat_id = if let Some(existing) = existing {
        if existing.owner_user_id != owner_id {
            return Err(AppError::Conflict(
                "этот чат уже подключён другим пользователем".to_owned(),
            ));
        }
        sqlx::query(
            "UPDATE managed_chats
             SET chat_type = $1, title = $2, is_active = $3, updated_at = CURRENT_TIMESTAMP
             WHERE id = $4",
        )
        .bind(chat_type)
        .bind(title)
        .bind(true)
        .bind(existing.id)
        .execute(&mut *transaction)
        .await?;
        existing.id
    } else {
        let public_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO managed_chats
                (public_id, chat_id, chat_type, title, owner_user_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(public_id)
        .bind(telegram_chat_id)
        .bind(chat_type)
        .bind(title)
        .bind(owner_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query_scalar::<_, i64>("SELECT id FROM managed_chats WHERE chat_id = $1")
            .bind(telegram_chat_id)
            .fetch_one(&mut *transaction)
            .await?
    };

    sqlx::query(
        "INSERT INTO chat_members_access (chat_ref_id, user_id, role)
         VALUES ($1, $2, 'owner')
         ON CONFLICT (chat_ref_id, user_id) DO UPDATE SET role = 'owner'",
    )
    .bind(chat_id)
    .bind(owner_id)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("UPDATE users SET active_managed_chat_id = $1 WHERE id = $2")
        .bind(chat_id)
        .bind(owner_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;

    get_by_id(db, chat_id)
        .await?
        .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))
}

pub async fn get_by_id(db: &Db, id: i64) -> Result<Option<ManagedChatRow>, AppError> {
    let chat = sqlx::query_as::<_, ManagedChatRow>(&format!(
        "SELECT {CHAT_COLUMNS} FROM managed_chats WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(chat)
}

pub async fn get_by_public_id(
    db: &Db,
    public_id: &str,
) -> Result<Option<ManagedChatRow>, AppError> {
    let chat = sqlx::query_as::<_, ManagedChatRow>(&format!(
        "SELECT {CHAT_COLUMNS} FROM managed_chats WHERE public_id = $1"
    ))
    .bind(public_id)
    .fetch_optional(db)
    .await?;
    Ok(chat)
}

pub async fn get_by_chat_id(
    db: &Db,
    telegram_chat_id: i64,
) -> Result<Option<ManagedChatRow>, AppError> {
    let chat = sqlx::query_as::<_, ManagedChatRow>(&format!(
        "SELECT {CHAT_COLUMNS} FROM managed_chats WHERE chat_id = $1"
    ))
    .bind(telegram_chat_id)
    .fetch_optional(db)
    .await?;
    Ok(chat)
}

pub async fn list_for_user(db: &Db, user_id: i64) -> Result<Vec<ManagedChatAccessRow>, AppError> {
    let chats = sqlx::query_as::<_, ManagedChatAccessRow>(
        "SELECT m.id, m.public_id, m.chat_id, m.chat_type, m.title, m.owner_user_id, \
                m.default_thread_id, m.default_mode, \
                CAST(m.allow_post_dm AS INTEGER) AS allow_post_dm, \
                CAST(m.is_active AS INTEGER) AS is_active, a.role \
         FROM managed_chats m
         JOIN chat_members_access a ON a.chat_ref_id = m.id
         WHERE a.user_id = $1 AND m.is_active = $2
         ORDER BY m.title, m.id",
    )
    .bind(user_id)
    .bind(true)
    .fetch_all(db)
    .await?;
    Ok(chats)
}

pub async fn role_for_user(
    db: &Db,
    chat_id: i64,
    user_id: i64,
) -> Result<Option<String>, AppError> {
    let role = sqlx::query_scalar::<_, String>(
        "SELECT role FROM chat_members_access WHERE chat_ref_id = $1 AND user_id = $2",
    )
    .bind(chat_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(role)
}

pub async fn set_active(db: &Db, user_id: i64, chat_id: i64) -> Result<ManagedChatRow, AppError> {
    let chat = get_by_id(db, chat_id)
        .await?
        .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))?;
    if chat.is_active != 1 {
        return Err(AppError::Conflict("чат отключён".to_owned()));
    }
    if role_for_user(db, chat_id, user_id).await?.is_none() {
        return Err(AppError::Forbidden);
    }
    let updated = sqlx::query("UPDATE users SET active_managed_chat_id = $1 WHERE id = $2")
        .bind(chat_id)
        .bind(user_id)
        .execute(db)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound("user row".to_owned()));
    }
    Ok(chat)
}

pub async fn active_for_user(db: &Db, user_id: i64) -> Result<Option<ManagedChatRow>, AppError> {
    let chat_id = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT active_managed_chat_id FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .flatten();
    let Some(chat_id) = chat_id else {
        return Ok(None);
    };
    let chat = get_by_id(db, chat_id).await?;
    match chat {
        Some(chat)
            if chat.is_active == 1 && role_for_user(db, chat_id, user_id).await?.is_some() =>
        {
            Ok(Some(chat))
        }
        _ => Ok(None),
    }
}

pub async fn set_default_mode(
    db: &Db,
    chat_id: i64,
    owner_id: i64,
    mode: &str,
) -> Result<(), AppError> {
    if !matches!(mode, "nick" | "anon") {
        return Err(AppError::InvalidInput(
            "mode must be nick or anon".to_owned(),
        ));
    }
    let updated = sqlx::query(
        "UPDATE managed_chats SET default_mode = $1, updated_at = CURRENT_TIMESTAMP
         WHERE id = $2 AND owner_user_id = $3",
    )
    .bind(mode)
    .bind(chat_id)
    .bind(owner_id)
    .execute(db)
    .await?;
    require_owner_update(updated.rows_affected())
}

pub async fn set_allow_post_dm(
    db: &Db,
    chat_id: i64,
    owner_id: i64,
    allowed: bool,
) -> Result<(), AppError> {
    let updated = sqlx::query(
        "UPDATE managed_chats SET allow_post_dm = $1, updated_at = CURRENT_TIMESTAMP
         WHERE id = $2 AND owner_user_id = $3",
    )
    .bind(allowed)
    .bind(chat_id)
    .bind(owner_id)
    .execute(db)
    .await?;
    require_owner_update(updated.rows_affected())
}

pub async fn set_default_thread(
    db: &Db,
    chat_id: i64,
    owner_id: i64,
    thread_id: Option<i64>,
) -> Result<(), AppError> {
    let updated = sqlx::query(
        "UPDATE managed_chats SET default_thread_id = $1, updated_at = CURRENT_TIMESTAMP
         WHERE id = $2 AND owner_user_id = $3",
    )
    .bind(thread_id)
    .bind(chat_id)
    .bind(owner_id)
    .execute(db)
    .await?;
    require_owner_update(updated.rows_affected())
}

pub async fn deactivate(db: &Db, telegram_chat_id: i64) -> Result<(), AppError> {
    let mut transaction = db.begin().await?;
    let chat =
        sqlx::query_scalar::<_, Option<i64>>("SELECT id FROM managed_chats WHERE chat_id = $1")
            .bind(telegram_chat_id)
            .fetch_optional(&mut *transaction)
            .await?
            .flatten();
    if let Some(chat_id) = chat {
        sqlx::query(
            "UPDATE users SET active_managed_chat_id = NULL
             WHERE active_managed_chat_id = $1",
        )
        .bind(chat_id)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE managed_chats SET is_active = $1, updated_at = CURRENT_TIMESTAMP WHERE id = $2",
        )
        .bind(false)
        .bind(chat_id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn migrate_chat_id(db: &Db, old_chat_id: i64, new_chat_id: i64) -> Result<(), AppError> {
    if old_chat_id == new_chat_id {
        return Ok(());
    }
    let mut transaction = db.begin().await?;
    let updated = sqlx::query(
        "UPDATE managed_chats SET chat_id = $1, updated_at = CURRENT_TIMESTAMP
         WHERE chat_id = $2",
    )
    .bind(new_chat_id)
    .bind(old_chat_id)
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound("managed chat".to_owned()));
    }
    sqlx::query("UPDATE group_posts SET target_chat_id = $1 WHERE target_chat_id = $2")
        .bind(new_chat_id)
        .bind(old_chat_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn unbind(db: &Db, chat_id: i64, owner_id: i64) -> Result<(), AppError> {
    let updated = sqlx::query("DELETE FROM managed_chats WHERE id = $1 AND owner_user_id = $2")
        .bind(chat_id)
        .bind(owner_id)
        .execute(db)
        .await?;
    require_owner_update(updated.rows_affected())
}

pub async fn create_invite(
    db: &Db,
    chat_id: i64,
    owner_id: i64,
) -> Result<ChatJoinInviteRow, AppError> {
    let chat = get_by_id(db, chat_id)
        .await?
        .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))?;
    if chat.owner_user_id != owner_id {
        return Err(AppError::Forbidden);
    }
    let token = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO chat_join_invites (token, chat_ref_id, created_by_user_id)
         VALUES ($1, $2, $3)",
    )
    .bind(&token)
    .bind(chat_id)
    .bind(owner_id)
    .execute(db)
    .await?;
    get_invite(db, &token)
        .await?
        .ok_or_else(|| AppError::NotFound("chat invite".to_owned()))
}

pub async fn get_invite(db: &Db, token: &str) -> Result<Option<ChatJoinInviteRow>, AppError> {
    let invite = sqlx::query_as::<_, ChatJoinInviteRow>(
        "SELECT token, chat_ref_id, created_by_user_id, used_by_user_id, status
         FROM chat_join_invites WHERE token = $1",
    )
    .bind(token)
    .fetch_optional(db)
    .await?;
    Ok(invite)
}

pub async fn redeem_invite(db: &Db, token: &str, user_id: i64) -> Result<ManagedChatRow, AppError> {
    let mut transaction = db.begin().await?;
    let invite = sqlx::query_as::<_, ChatJoinInviteRow>(
        "SELECT token, chat_ref_id, created_by_user_id, used_by_user_id, status
         FROM chat_join_invites WHERE token = $1",
    )
    .bind(token)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| AppError::NotFound("chat invite".to_owned()))?;
    if invite.created_by_user_id == user_id {
        return Err(AppError::Conflict(
            "владелец уже имеет доступ к чату".to_owned(),
        ));
    }
    if invite.status != "open" || invite.used_by_user_id.is_some() {
        return Err(AppError::Conflict(
            "приглашение уже использовано".to_owned(),
        ));
    }
    let chat = sqlx::query_as::<_, ManagedChatRow>(&format!(
        "SELECT {CHAT_COLUMNS} FROM managed_chats WHERE id = $1"
    ))
    .bind(invite.chat_ref_id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))?;
    if chat.is_active != 1 {
        return Err(AppError::Conflict("чат отключён".to_owned()));
    }
    let inserted = sqlx::query(
        "INSERT INTO chat_members_access (chat_ref_id, user_id, role)
         VALUES ($1, $2, 'poster')
         ON CONFLICT (chat_ref_id, user_id) DO NOTHING",
    )
    .bind(chat.id)
    .bind(user_id)
    .execute(&mut *transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::Conflict(
            "у вас уже есть доступ к этому чату".to_owned(),
        ));
    }
    let updated = sqlx::query(
        "UPDATE chat_join_invites
         SET status = 'used', used_by_user_id = $1, used_at = CURRENT_TIMESTAMP
         WHERE token = $2 AND status = 'open'",
    )
    .bind(user_id)
    .bind(token)
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(AppError::Conflict(
            "приглашение уже использовано".to_owned(),
        ));
    }
    sqlx::query("UPDATE users SET active_managed_chat_id = $1 WHERE id = $2")
        .bind(chat.id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(chat)
}

pub async fn revoke_invite(db: &Db, token: &str, owner_id: i64) -> Result<(), AppError> {
    let updated = sqlx::query(
        "UPDATE chat_join_invites SET status = 'revoked'
         WHERE token = $1 AND status = 'open' AND chat_ref_id IN
             (SELECT id FROM managed_chats WHERE owner_user_id = $2)",
    )
    .bind(token)
    .bind(owner_id)
    .execute(db)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound("open chat invite".to_owned()));
    }
    Ok(())
}

fn require_owner_update(rows_affected: u64) -> Result<(), AppError> {
    if rows_affected == 0 {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}
