use std::sync::Arc;

use teloxide::{
    payloads::SendMessageSetters,
    requests::Requester,
    types::{
        CallbackQuery, ChatId, ChatKind, ChatMemberKind, ChatMemberUpdated, Message, PublicChatKind,
    },
};

use super::{callback_chat_id, ensure_user, public_profile, saved};
use crate::{
    db::{
        dialogs, groups, managed_chats,
        managed_chats::ManagedChatRow,
        moderation,
        users::{self, UserRow},
    },
    error::AppError,
    services::links,
    state::{AppState, PendingAction},
    ui,
};

pub async fn list(state: &AppState, message: &Message) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    list_for_user(state, &user, message.chat.id).await
}

pub async fn list_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
) -> Result<(), AppError> {
    let chats = managed_chats::list_for_user(&state.db, user.id).await?;
    let (group_url, channel_url) = links::connect_links_for_state(state).await?;
    let mut keyboard = ui::managed_connect_keyboard(&group_url, &channel_url)?;
    let mut rows = Vec::new();
    for item in chats {
        let active = user.active_managed_chat_id == Some(item.chat.id);
        let label = format!(
            "{}{} · {}",
            if active { "✅ " } else { "" },
            item.chat.title,
            if item.role == "owner" {
                "владелец"
            } else {
                "соавтор"
            }
        );
        rows.push(vec![teloxide::types::InlineKeyboardButton::callback(
            label,
            format!("mc_select:{}", item.chat.public_id),
        )]);
    }
    rows.append(&mut keyboard.inline_keyboard);
    keyboard.inline_keyboard = rows;
    state
        .bot
        .send_message(
            chat_id,
            "Мои группы и каналы. Выберите чат или подключите новый:",
        )
        .reply_markup(keyboard)
        .await?;
    Ok(())
}

pub async fn show_settings(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    public_id: &str,
) -> Result<(), AppError> {
    let chat = chat_by_public_id(state, public_id).await?;
    let role = managed_chats::role_for_user(&state.db, chat.id, user.id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if role != "owner" {
        state
            .bot
            .send_message(
                chat_id,
                format!(
                    "Чат «{}» подключён вам как соавтора. Используйте /post для публикации.",
                    chat.title
                ),
            )
            .reply_markup(ui::back_keyboard())
            .await?;
        return Ok(());
    }
    let thread = chat
        .default_thread_id
        .map(|value| value.to_string())
        .unwrap_or_else(|| "не установлена".to_owned());
    let text = format!(
        "Настройки чата «{}»\nТип: {}\nПодпись по умолчанию: {}\nКнопка ЛС автору: {}\nТема по умолчанию: {}",
        chat.title,
        chat.chat_type,
        if chat.default_mode == "nick" {
            "внутренний ник/тег"
        } else {
            "полный аноним"
        },
        if chat.allow_post_dm == 1 {
            "ВКЛ"
        } else {
            "ВЫКЛ"
        },
        thread
    );
    state
        .bot
        .send_message(chat_id, text)
        .reply_markup(ui::managed_settings_keyboard(
            &chat.public_id,
            chat.default_mode == "nick",
            chat.allow_post_dm == 1,
        ))
        .await?;
    Ok(())
}

pub async fn callback(state: &AppState, query: &CallbackQuery) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let chat_id = callback_chat_id(query)?;
    let Some(data) = query.data.as_deref() else {
        return Ok(());
    };

    if data == "mc_back" {
        return list_for_user(state, &user, chat_id).await;
    }
    if let Some(public_id) = data.strip_prefix("mc_select:") {
        managed_chats::set_active(
            &state.db,
            user.id,
            chat_by_public_id(state, public_id).await?.id,
        )
        .await?;
        return show_settings(state, &user, chat_id, public_id).await;
    }
    if let Some(rest) = data.strip_prefix("mc_mode:") {
        let (public_id, mode) = split_callback_value(rest)?;
        let chat = chat_by_public_id(state, public_id).await?;
        require_owner(&chat, &user)?;
        managed_chats::set_default_mode(&state.db, chat.id, user.id, mode).await?;
        return show_settings(state, &user, chat_id, public_id).await;
    }
    if let Some(rest) = data.strip_prefix("mc_dm:") {
        let (public_id, value) = split_callback_value(rest)?;
        let chat = chat_by_public_id(state, public_id).await?;
        require_owner(&chat, &user)?;
        managed_chats::set_allow_post_dm(&state.db, chat.id, user.id, parse_flag(value)?).await?;
        return show_settings(state, &user, chat_id, public_id).await;
    }
    if let Some(public_id) = data.strip_prefix("mc_thread:") {
        let chat = chat_by_public_id(state, public_id).await?;
        require_owner(&chat, &user)?;
        state
            .set_pending(user.id, PendingAction::ManagedThread(public_id.to_owned()))
            .await;
        state
            .bot
            .send_message(
                chat_id,
                "Введите ID темы форума или - для сброса настройки:",
            )
            .await?;
        return Ok(());
    }
    if let Some(public_id) = data.strip_prefix("mc_invite:") {
        let chat = chat_by_public_id(state, public_id).await?;
        require_owner(&chat, &user)?;
        let invite = managed_chats::create_invite(&state.db, chat.id, user.id).await?;
        let url = links::start_link_for_state(state, &format!("joinchat_{}", invite.token)).await?;
        state
            .bot
            .send_message(chat_id, format!("Одноразовая ссылка для соавтора:\n{url}"))
            .reply_markup(ui::managed_invite_keyboard(&invite.token))
            .await?;
        return Ok(());
    }
    if let Some(token) = data.strip_prefix("mc_revoke:") {
        let invite = managed_chats::get_invite(&state.db, token)
            .await?
            .ok_or_else(|| AppError::NotFound("chat invite".to_owned()))?;
        let chat = managed_chats::get_by_id(&state.db, invite.chat_ref_id)
            .await?
            .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))?;
        require_owner(&chat, &user)?;
        managed_chats::revoke_invite(&state.db, token, user.id).await?;
        state
            .bot
            .send_message(chat_id, "Ссылка отозвана")
            .reply_markup(ui::back_keyboard())
            .await?;
        return Ok(());
    }
    if let Some(public_id) = data.strip_prefix("mc_unbind:") {
        let chat = chat_by_public_id(state, public_id).await?;
        require_owner(&chat, &user)?;
        managed_chats::unbind(&state.db, chat.id, user.id).await?;
        state
            .bot
            .send_message(chat_id, "Чат отвязан. Посты сохранены.")
            .reply_markup(ui::back_keyboard())
            .await?;
        return Ok(());
    }
    if let Some(public_id) = data.strip_prefix("post_contact:") {
        return request_author_dialog(state, query, &user, public_id).await;
    }
    if let Some(public_id) = data.strip_prefix("post_save:") {
        let post = post_by_public_id(state, public_id).await?;
        if post.allow_dm != 1 || post.status != "sent" {
            return Err(AppError::Forbidden);
        }
        let author = post_author(state, &post).await?;
        return saved::request_between(state, &user, &author).await;
    }
    if let Some(public_id) = data.strip_prefix("post_block:") {
        let post = post_by_public_id(state, public_id).await?;
        let author = post_author(state, &post).await?;
        block_author(state, &user, &author).await?;
        state
            .bot
            .send_message(chat_id, "Пользователь заблокирован")
            .await?;
        return Ok(());
    }
    if let Some(public_id) = data.strip_prefix("post_report:") {
        let post = post_by_public_id(state, public_id).await?;
        moderation::create_report(
            &state.db,
            user.id,
            Some(post.author_id),
            Some(post.id),
            "managed post report",
        )
        .await?;
        state
            .bot
            .send_message(chat_id, "Репорт отправлен администраторам")
            .await?;
        return Ok(());
    }
    Ok(())
}

pub async fn set_thread_from_text(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    public_id: &str,
    text: &str,
) -> Result<(), AppError> {
    let chat = chat_by_public_id(state, public_id).await?;
    require_owner(&chat, user)?;
    let value = text.trim();
    let thread_id = if value == "-" || value == "0" {
        None
    } else {
        let parsed = value
            .parse::<i64>()
            .map_err(|_| AppError::InvalidInput("thread must be an integer".to_owned()))?;
        i32::try_from(parsed)
            .map_err(|_| AppError::InvalidInput("message thread id is out of range".to_owned()))?;
        Some(parsed)
    };
    managed_chats::set_default_thread(&state.db, chat.id, user.id, thread_id).await?;
    state
        .bot
        .send_message(chat_id, "Тема по умолчанию обновлена")
        .await?;
    show_settings(state, user, chat_id, public_id).await
}

pub async fn open_post_deep_link(
    state: &AppState,
    message: &Message,
    user: &UserRow,
    post_public_id: &str,
) -> Result<(), AppError> {
    let post = post_by_public_id(state, post_public_id).await?;
    if post.status != "sent" {
        return Err(AppError::Conflict("пост ещё не опубликован".to_owned()));
    }
    if post.allow_dm != 1 {
        return Err(AppError::Forbidden);
    }
    let author = post_author(state, &post).await?;
    if author.id == user.id {
        return Err(AppError::InvalidInput(
            "Нельзя начать диалог с самим собой".to_owned(),
        ));
    }
    let text = if post.show_alias == 1 {
        let profile = public_profile(&author);
        format!(
            "Автор поста: {} [@{}]\n{}",
            profile.nickname, profile.tag, profile.bio
        )
    } else {
        "Анонимный автор поста".to_owned()
    };
    state
        .bot
        .send_message(message.chat.id, text)
        .reply_markup(ui::managed_post_keyboard(&post.post_public_id))
        .await?;
    Ok(())
}

pub async fn redeem_invite(
    state: &AppState,
    message: &Message,
    user: &UserRow,
    token: &str,
) -> Result<(), AppError> {
    let chat = managed_chats::redeem_invite(&state.db, token, user.id).await?;
    state
        .bot
        .send_message(
            message.chat.id,
            format!(
                "Вы добавлены как соавтор чата «{}». Используйте /post для публикации.",
                chat.title
            ),
        )
        .reply_markup(ui::back_keyboard())
        .await?;
    Ok(())
}

pub async fn chat_member_updated(
    state: Arc<AppState>,
    update: ChatMemberUpdated,
) -> Result<(), AppError> {
    let ChatKind::Public(public) = &update.chat.kind else {
        return Ok(());
    };
    let chat_type = match &public.kind {
        PublicChatKind::Group(_) => "group",
        PublicChatKind::Supergroup(_) => "supergroup",
        PublicChatKind::Channel(_) => "channel",
    };
    let telegram_chat_id = update.chat.id.0;
    if matches!(
        &update.new_chat_member.kind,
        ChatMemberKind::Left | ChatMemberKind::Banned(_)
    ) {
        let previous = managed_chats::get_by_chat_id(&state.db, telegram_chat_id).await?;
        managed_chats::deactivate(&state.db, telegram_chat_id).await?;
        if let Some(chat) = previous {
            if let Some(owner) = users::get_by_id(&state.db, chat.owner_user_id).await? {
                let _ = state
                    .bot
                    .send_message(
                        ChatId(owner.telegram_id),
                        format!("Бот отключён от чата «{}».", chat.title),
                    )
                    .await;
            }
        }
        return Ok(());
    }
    if !can_publish(&update.new_chat_member.kind, chat_type) {
        managed_chats::deactivate(&state.db, telegram_chat_id).await?;
        state
            .bot
            .send_message(
                ChatId(i64::try_from(update.from.id.0).map_err(|_| {
                    AppError::InvalidInput("telegram user id is out of range".to_owned())
                })?),
                "Дайте боту право отправлять сообщения, затем добавьте его снова.",
            )
            .await?;
        return Ok(());
    }
    let user = ensure_user(&state, &update.from).await?;
    let title = public
        .title
        .clone()
        .unwrap_or_else(|| "Без названия".to_owned());
    let chat =
        managed_chats::register_or_update(&state.db, user.id, telegram_chat_id, chat_type, &title)
            .await?;
    state
        .bot
        .send_message(
            ChatId(user.telegram_id),
            format!("Чат «{}» подключён. Настройте публикации:", chat.title),
        )
        .reply_markup(ui::managed_settings_keyboard(
            &chat.public_id,
            chat.default_mode == "nick",
            chat.allow_post_dm == 1,
        ))
        .await?;
    Ok(())
}

pub async fn migrate_message(state: &AppState, message: &Message) -> Result<bool, AppError> {
    let Some(new_chat_id) = message.migrate_to_chat_id() else {
        return Ok(false);
    };
    managed_chats::migrate_chat_id(&state.db, message.chat.id.0, new_chat_id.0).await?;
    Ok(true)
}

async fn request_author_dialog(
    state: &AppState,
    query: &CallbackQuery,
    user: &UserRow,
    post_public_id: &str,
) -> Result<(), AppError> {
    let post = post_by_public_id(state, post_public_id).await?;
    if post.status != "sent" {
        return Err(AppError::Conflict("пост ещё не опубликован".to_owned()));
    }
    if post.allow_dm != 1 {
        return Err(AppError::Forbidden);
    }
    let author = post_author(state, &post).await?;
    if author.id == user.id {
        return Err(AppError::InvalidInput(
            "Нельзя начать диалог с самим собой".to_owned(),
        ));
    }
    if moderation::is_blocked(&state.db, user.id, author.id).await?
        || moderation::is_blocked(&state.db, author.id, user.id).await?
    {
        return Err(AppError::Forbidden);
    }
    let link = dialogs::create_dm_link(&state.db, user.id, Some(author.id), Some(post.id)).await?;
    let profile = public_profile(user);
    state
        .bot
        .send_message(
            ChatId(author.telegram_id),
            format!(
                "{} [@{}] хочет анонимный диалог по вашему посту",
                profile.nickname, profile.tag
            ),
        )
        .reply_markup(ui::dm_request_keyboard(&link.token))
        .await?;
    state
        .bot
        .send_message(
            callback_chat_id(query)?,
            "Запрос на анонимный диалог отправлен автору",
        )
        .await?;
    Ok(())
}

async fn block_author(state: &AppState, user: &UserRow, author: &UserRow) -> Result<(), AppError> {
    if user.id == author.id {
        return Err(AppError::InvalidInput(
            "Нельзя заблокировать самого себя".to_owned(),
        ));
    }
    moderation::block(&state.db, user.id, author.id).await?;
    let (first, second) = if user.id < author.id {
        (user.id, author.id)
    } else {
        (author.id, user.id)
    };
    if let Some(session) = dialogs::active_between(&state.db, first, second).await? {
        dialogs::close(&state.db, session.id).await?;
    }
    Ok(())
}

async fn chat_by_public_id(state: &AppState, public_id: &str) -> Result<ManagedChatRow, AppError> {
    managed_chats::get_by_public_id(&state.db, public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("managed chat".to_owned()))
}

async fn post_by_public_id(
    state: &AppState,
    public_id: &str,
) -> Result<groups::GroupPostRow, AppError> {
    let post = groups::get_by_post_public_id(&state.db, public_id).await?;
    let post = match post {
        Some(post) => Some(post),
        None => groups::get_by_public_id(&state.db, public_id).await?,
    };
    post.ok_or_else(|| AppError::NotFound("group post".to_owned()))
}

async fn post_author(state: &AppState, post: &groups::GroupPostRow) -> Result<UserRow, AppError> {
    users::get_by_id(&state.db, post.author_user_id.unwrap_or(post.author_id))
        .await?
        .ok_or_else(|| AppError::NotFound("post author".to_owned()))
}

fn require_owner(chat: &ManagedChatRow, user: &UserRow) -> Result<(), AppError> {
    if chat.owner_user_id == user.id {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn split_callback_value(value: &str) -> Result<(&str, &str), AppError> {
    value
        .split_once(':')
        .ok_or_else(|| AppError::InvalidInput("invalid callback data".to_owned()))
}

fn parse_flag(value: &str) -> Result<bool, AppError> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(AppError::InvalidInput("invalid callback value".to_owned())),
    }
}

fn can_publish(member: &ChatMemberKind, chat_type: &str) -> bool {
    match member {
        ChatMemberKind::Owner(_) => true,
        ChatMemberKind::Administrator(_) => chat_type != "channel" || member.can_post_messages(),
        ChatMemberKind::Member => chat_type != "channel",
        ChatMemberKind::Restricted(restricted) => {
            chat_type != "channel" && restricted.is_member && restricted.can_send_messages
        }
        ChatMemberKind::Left | ChatMemberKind::Banned(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_callback_values_are_split_once() {
        assert!(matches!(split_callback_value("abc:1"), Ok(("abc", "1"))));
        assert!(split_callback_value("abc").is_err());
    }
}
