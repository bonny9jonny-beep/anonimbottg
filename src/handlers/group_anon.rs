use std::time::Duration;

use teloxide::{
    payloads::SendMessageSetters,
    requests::Requester,
    types::{CallbackQuery, ChatId, InlineKeyboardButton, InlineKeyboardMarkup, Message},
};

use super::{callback_chat_id, ensure_user, public_profile};
use crate::{
    db::{
        catalog::GroupCatalogRow,
        dialogs, groups,
        groups::{GroupPostRow, NewGroupPost},
        managed_chats::{self, ManagedChatRow},
        moderation,
        users::{self, UserRow},
    },
    error::AppError,
    services::routing,
    state::{AppState, PostDraft},
    ui,
};

pub async fn create(
    state: &AppState,
    message: &Message,
    args: Option<&str>,
) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let options = GroupOptions::parse(args)?;
    let replied = message.reply_to_message();
    let replied_text = replied.and_then(|reply| reply.text());
    let replied_caption = replied.and_then(|reply| reply.caption());
    let use_replied_media =
        replied.is_some() && (replied_caption.is_some() || replied_text.is_none());
    let (source_chat_id, source_message_id) = if use_replied_media {
        replied
            .map(|reply| (Some(reply.chat.id.0), Some(i64::from(reply.id.0))))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };
    let body = if let Some(text) = replied_text.filter(|_| !use_replied_media) {
        text.to_owned()
    } else if !options.body.is_empty() {
        options.body
    } else {
        replied_caption.unwrap_or_default().to_owned()
    };
    if source_chat_id.is_none() && body.is_empty() {
        return Err(AppError::InvalidInput(
            "Использование: /post [nick|anon] [thread:ID] текст или ответом на медиа".to_owned(),
        ));
    }
    let draft = PostDraft {
        body,
        signature_mode: options.signature_explicit.then_some(options.signature_mode),
        thread_id: options.thread_id,
        source_chat_id,
        source_message_id,
    };
    begin_post(state, &user, message.chat.id, draft).await
}

pub async fn create_menu_post(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    signature_mode: &str,
    body: &str,
) -> Result<(), AppError> {
    begin_post(
        state,
        user,
        chat_id,
        PostDraft {
            body: body.to_owned(),
            signature_mode: Some(signature_mode.to_owned()),
            thread_id: None,
            source_chat_id: None,
            source_message_id: None,
        },
    )
    .await
}

pub async fn create_catalog_post(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    catalog_group: &GroupCatalogRow,
    signature_mode: &str,
    body: &str,
) -> Result<(), AppError> {
    check_post_rate_limit(state, user.id).await?;
    create_legacy_preview(
        state,
        user,
        chat_id,
        catalog_group.telegram_chat_id,
        Some(catalog_group.id),
        PostDraft {
            body: body.to_owned(),
            signature_mode: Some(signature_mode.to_owned()),
            thread_id: None,
            source_chat_id: None,
            source_message_id: None,
        },
    )
    .await
}

async fn begin_post(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    draft: PostDraft,
) -> Result<(), AppError> {
    if draft.body.trim().is_empty() && draft.source_chat_id.is_none() {
        return Err(AppError::InvalidInput(
            "Текст группового поста не может быть пустым".to_owned(),
        ));
    }
    check_post_rate_limit(state, user.id).await?;
    let chats = managed_chats::list_for_user(&state.db, user.id).await?;
    if chats.is_empty() {
        let target_group_id = state.config.target_group_id.ok_or_else(|| {
            AppError::InvalidInput(
                "Сначала подключите группу через /groups или настройте TARGET_GROUP_ID".to_owned(),
            )
        })?;
        return create_legacy_preview(state, user, chat_id, target_group_id, None, draft).await;
    }

    let active = managed_chats::active_for_user(&state.db, user.id).await?;
    let selected = active.or_else(|| {
        if chats.len() == 1 {
            chats.first().map(|item| item.chat.clone())
        } else {
            None
        }
    });
    if let Some(chat) = selected {
        return create_managed_preview(state, user, chat_id, &chat, draft).await;
    }

    state.set_post_draft(user.id, draft).await;
    let rows = chats
        .into_iter()
        .map(|item| {
            vec![InlineKeyboardButton::callback(
                item.chat.title,
                format!("post_pick:{}", item.chat.public_id),
            )]
        })
        .chain(std::iter::once(vec![InlineKeyboardButton::callback(
            "❌ Отмена",
            "post_draft_cancel",
        )]))
        .collect::<Vec<_>>();
    state
        .bot
        .send_message(chat_id, "Выберите чат для публикации:")
        .reply_markup(InlineKeyboardMarkup::new(rows))
        .await?;
    Ok(())
}

async fn create_managed_preview(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    chat: &ManagedChatRow,
    draft: PostDraft,
) -> Result<(), AppError> {
    let signature_mode = draft
        .signature_mode
        .as_deref()
        .unwrap_or(chat.default_mode.as_str());
    let post = groups::insert_group_post(
        &state.db,
        NewGroupPost {
            author_id: user.id,
            target_chat_id: chat.chat_id,
            managed_chat_id: Some(chat.id),
            catalog_group_id: None,
            source_chat_id: draft.source_chat_id,
            source_message_id: draft.source_message_id,
            thread_id: draft.thread_id.or(chat.default_thread_id),
            signature_mode,
            body: if draft.body.is_empty() {
                None
            } else {
                Some(draft.body.as_str())
            },
            show_alias: true,
            allow_dm: chat.allow_post_dm == 1,
        },
    )
    .await?;
    send_preview(state, user, chat_id, &post).await
}

async fn create_legacy_preview(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    target_chat_id: i64,
    catalog_group_id: Option<i64>,
    draft: PostDraft,
) -> Result<(), AppError> {
    if draft.body.trim().is_empty() && draft.source_chat_id.is_none() {
        return Err(AppError::InvalidInput(
            "Текст группового поста не может быть пустым".to_owned(),
        ));
    }
    let signature_mode = draft.signature_mode.as_deref().unwrap_or("anonymous");
    let body = draft.body.as_str();
    let post = if draft.source_chat_id.is_none() && draft.thread_id.is_none() {
        match catalog_group_id {
            Some(catalog_group_id) => {
                groups::create_catalog_group_post(
                    &state.db,
                    user.id,
                    catalog_group_id,
                    target_chat_id,
                    signature_mode,
                    body,
                )
                .await?
            }
            None => {
                groups::create_group_post(
                    &state.db,
                    user.id,
                    target_chat_id,
                    None,
                    None,
                    None,
                    signature_mode,
                    Some(body),
                )
                .await?
            }
        }
    } else {
        groups::insert_group_post(
            &state.db,
            NewGroupPost {
                author_id: user.id,
                target_chat_id,
                managed_chat_id: None,
                catalog_group_id,
                source_chat_id: draft.source_chat_id,
                source_message_id: draft.source_message_id,
                thread_id: draft.thread_id,
                signature_mode,
                body: if body.is_empty() { None } else { Some(body) },
                show_alias: true,
                allow_dm: true,
            },
        )
        .await?
    };
    send_preview(state, user, chat_id, &post).await
}

async fn send_preview(
    state: &AppState,
    author: &UserRow,
    chat_id: ChatId,
    post: &GroupPostRow,
) -> Result<(), AppError> {
    let body = post.body.clone().unwrap_or_else(|| "[медиа]".to_owned());
    let formatted =
        routing::format_post_text(&author.nickname, &author.tag, &post.signature_mode, &body);
    let text = format!(
        "Превью поста:\n\n{formatted}\n\nКнопка связи: {}",
        if post.allow_dm == 1 {
            "ВКЛ"
        } else {
            "ВЫКЛ"
        }
    );
    state
        .bot
        .send_message(chat_id, text)
        .reply_markup(ui::group_preview_keyboard(
            &post.post_public_id,
            post.signature_mode == "nick",
            post.allow_dm == 1,
            post.show_alias == 1,
        ))
        .await?;
    Ok(())
}

pub async fn confirm_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    if post.author_id != user.id {
        return Err(AppError::Forbidden);
    }
    let author = users::get_by_id(&state.db, post.author_id)
        .await?
        .ok_or_else(|| AppError::NotFound("post author".to_owned()))?;
    match routing::publish_group_post(state, &post, &author).await {
        Ok(_) => {
            let target = if query
                .message
                .as_ref()
                .is_some_and(|message| message.chat.is_private())
            {
                callback_chat_id(query)?
            } else {
                ChatId(author.telegram_id)
            };
            state
                .bot
                .send_message(target, "Пост отправлен в группу")
                .await?;
        }
        Err(error) => {
            tracing::error!("group post publish failed");
            state
                .bot
                .send_message(
                    ChatId(author.telegram_id),
                    routing::publish_error_message(&error),
                )
                .await?;
        }
    }
    Ok(())
}

pub async fn cancel_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    if post.author_id != user.id {
        return Err(AppError::Forbidden);
    }
    groups::cancel(&state.db, post.id).await?;
    state
        .bot
        .send_message(callback_chat_id(query)?, "Пост отменён")
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub enum PreviewToggle {
    Signature(bool),
    DirectMessage(bool),
    Alias(bool),
}

pub async fn preview_toggle_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
    toggle: PreviewToggle,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    if post.author_id != user.id {
        return Err(AppError::Forbidden);
    }
    match toggle {
        PreviewToggle::Signature(is_nick) => {
            groups::set_signature_mode(
                &state.db,
                post.id,
                user.id,
                if is_nick { "nick" } else { "anonymous" },
            )
            .await?;
        }
        PreviewToggle::DirectMessage(allowed) => {
            groups::set_post_access(&state.db, post.id, user.id, post.show_alias == 1, allowed)
                .await?;
        }
        PreviewToggle::Alias(show) => {
            groups::set_post_access(&state.db, post.id, user.id, show, post.allow_dm == 1).await?;
        }
    }
    let updated = groups::get_by_post_public_id(&state.db, &post.post_public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group post".to_owned()))?;
    send_preview(state, &user, callback_chat_id(query)?, &updated).await
}

pub async fn select_chat_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let draft = state
        .take_post_draft(user.id)
        .await
        .ok_or_else(|| AppError::Conflict("черновик поста истёк".to_owned()))?;
    let chat = managed_chats::get_by_public_id(&state.db, public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))?;
    if managed_chats::role_for_user(&state.db, chat.id, user.id)
        .await?
        .is_none()
    {
        return Err(AppError::Forbidden);
    }
    managed_chats::set_active(&state.db, user.id, chat.id).await?;
    create_managed_preview(state, &user, callback_chat_id(query)?, &chat, draft).await
}

pub async fn cancel_draft_callback(
    state: &AppState,
    query: &CallbackQuery,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    state.take_post_draft(user.id).await;
    state
        .bot
        .send_message(callback_chat_id(query)?, "Создание поста отменено")
        .await?;
    Ok(())
}

pub async fn reply_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    let author = users::get_by_id(&state.db, post.author_id)
        .await?
        .ok_or_else(|| AppError::NotFound("post author".to_owned()))?;
    if user.id == author.id {
        return Err(AppError::InvalidInput(
            "Нельзя начать диалог с самим собой".to_owned(),
        ));
    }
    let link = dialogs::create_dm_link(&state.db, user.id, Some(author.id), Some(post.id)).await?;
    let user_profile = public_profile(&user);
    state
        .bot
        .send_message(
            ChatId(author.telegram_id),
            format!(
                "{} [@{}] хочет анонимный диалог",
                user_profile.nickname, user_profile.tag
            ),
        )
        .reply_markup(ui::dm_request_keyboard(&link.token))
        .await?;
    state
        .bot
        .send_message(
            callback_chat_id(query)?,
            "Запрос на диалог отправлен автору",
        )
        .await?;
    Ok(())
}

pub async fn save_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    let author = users::get_by_id(&state.db, post.author_id)
        .await?
        .ok_or_else(|| AppError::NotFound("post author".to_owned()))?;
    super::saved::request_between(state, &user, &author).await
}

pub async fn report_callback(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let post = group_post_for_query(state, query, public_id).await?;
    moderation::create_report(
        &state.db,
        user.id,
        Some(post.author_id),
        Some(post.id),
        "group post report",
    )
    .await?;
    state
        .bot
        .send_message(callback_chat_id(query)?, "Репорт отправлен администраторам")
        .await?;
    Ok(())
}

async fn group_post_for_query(
    state: &AppState,
    query: &CallbackQuery,
    public_id: &str,
) -> Result<GroupPostRow, AppError> {
    if let Some(message) = query.message.as_ref() {
        if let Some(post) =
            groups::get_by_message(&state.db, message.chat.id.0, i64::from(message.id.0)).await?
        {
            if post.group_message_id == Some(i64::from(message.id.0)) {
                return Ok(post);
            }
        }
    }
    group_post(state, public_id).await
}

async fn group_post(state: &AppState, public_id: &str) -> Result<GroupPostRow, AppError> {
    groups::get_by_public_id(&state.db, public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group post".to_owned()))
}

async fn check_post_rate_limit(state: &AppState, user_id: i64) -> Result<(), AppError> {
    let allowed = state
        .limiter
        .allow(
            "group_post",
            user_id,
            state.config.rate_limit_posts_per_minute,
            Duration::from_secs(60),
        )
        .await;
    if allowed {
        Ok(())
    } else {
        Err(AppError::RateLimited(
            "Слишком частые групповые посты".to_owned(),
        ))
    }
}

pub(crate) struct GroupOptions {
    pub(crate) signature_mode: String,
    pub(crate) signature_explicit: bool,
    pub(crate) thread_id: Option<i64>,
    pub(crate) body: String,
}

impl GroupOptions {
    pub(crate) fn parse(args: Option<&str>) -> Result<Self, AppError> {
        let mut rest = args.unwrap_or_default().trim();
        let mut signature_mode = "anonymous".to_owned();
        let mut signature_explicit = false;
        if let Some((option, after)) = take_first_word(rest) {
            match option {
                "nick" => {
                    signature_mode = "nick".to_owned();
                    signature_explicit = true;
                    rest = after;
                }
                "anon" | "anonymous" => {
                    signature_mode = "anonymous".to_owned();
                    signature_explicit = true;
                    rest = after;
                }
                _ => {}
            }
        }

        let mut thread_id = None;
        if let Some((option, after)) = take_first_word(rest) {
            if let Some(raw_thread_id) = option.strip_prefix("thread:") {
                let parsed = raw_thread_id
                    .parse::<i64>()
                    .map_err(|_| AppError::InvalidInput("thread must be an integer".to_owned()))?;
                i32::try_from(parsed).map_err(|_| {
                    AppError::InvalidInput("message thread id is out of range".to_owned())
                })?;
                thread_id = Some(parsed);
                rest = after;
            }
        }

        Ok(Self {
            signature_mode,
            signature_explicit,
            thread_id,
            body: rest.trim().to_owned(),
        })
    }
}

fn take_first_word(value: &str) -> Option<(&str, &str)> {
    let split_at = value.find(char::is_whitespace).unwrap_or(value.len());
    if split_at == 0 {
        return None;
    }
    Some((&value[..split_at], value[split_at..].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_options_parse_signature_thread_and_body() {
        match GroupOptions::parse(Some("nick thread:42 hello world")) {
            Ok(options) => {
                assert_eq!(options.signature_mode, "nick");
                assert!(options.signature_explicit);
                assert_eq!(options.thread_id, Some(42));
                assert_eq!(options.body, "hello world");
            }
            Err(error) => panic!("failed to parse options: {error}"),
        }
    }

    #[test]
    fn group_options_keep_managed_default_when_mode_is_not_given() {
        match GroupOptions::parse(Some("hello")) {
            Ok(options) => {
                assert!(!options.signature_explicit);
                assert_eq!(options.body, "hello");
            }
            Err(error) => panic!("failed to parse options: {error}"),
        }
    }
}
