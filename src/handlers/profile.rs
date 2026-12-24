use std::time::Duration;

use teloxide::{
    payloads::SendMessageSetters,
    requests::Requester,
    types::{ChatId, Message},
};

use super::{ensure_user, public_profile, required_args};
use crate::{
    db::users::{self, UserRow},
    error::AppError,
    services::nicknames,
    state::AppState,
    ui,
};

pub const TUTORIAL: &str = include_str!("../../docs/TUTORIAL.md");

pub const HELP: &str = "Анонимный бот:\n/search — начать поиск\n/next — следующий собеседник\n/stop — завершить диалог\n/nick <ник> — изменить ник\n/tag <тег> — изменить тег\n/bio <текст> — статус\n/saved — сохранённые\n/open <public_id> — открыть сохранённый диалог\n/groups — мои группы и каналы\n/post [nick|anon] [thread:ID] текст — пост в выбранный чат (алиас /group)\n/catalog — каталог групп\n/joingroup <public_id> — заявка в catalog-группу\n/grouprequests — заявки для администратора\n/cgroup <public_id> [nick|anon] текст — пост в catalog-группу\n/dm <public_id> — пригласить в ЛС\n/profile — моя анонимная карточка\n/menu — главное меню\n/tutorial — как пользоваться ботом\n\nBotFather: Allow Groups → Turn groups on. Для канала нужен Post messages.";

pub async fn start(
    state: &AppState,
    message: &Message,
    args: Option<&str>,
) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    if let Some(payload) = args.filter(|args| args.starts_with("to_")) {
        return super::dm_anon::open_deep_link(state, message, &user, &payload[3..]).await;
    }
    if let Some(payload) = args.filter(|args| args.starts_with("p_")) {
        return super::managed::open_post_deep_link(state, message, &user, &payload[2..]).await;
    }
    if let Some(payload) = args.filter(|args| args.starts_with("joinchat_")) {
        return super::managed::redeem_invite(state, message, &user, &payload[9..]).await;
    }
    state.pending.lock().await.remove(&user.id);
    super::menu::show_main(state, &user, message.chat.id).await
}

pub async fn profile(state: &AppState, message: &Message) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    profile_for_user(state, &user, message.chat.id).await
}

pub async fn profile_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
) -> Result<(), AppError> {
    let profile = public_profile(user);
    let bio = if profile.bio.is_empty() {
        "без статуса"
    } else {
        profile.bio.as_str()
    };
    let text = format!(
        "Ник: {}\nТег: @{}\nСтатус: {}\nPublic ID: {}",
        profile.nickname, profile.tag, bio, profile.public_id
    );
    state
        .bot
        .send_message(chat_id, text)
        .reply_markup(ui::back_keyboard())
        .await?;
    Ok(())
}

pub async fn help(state: &AppState, message: &Message) -> Result<(), AppError> {
    help_for_user(state, message.chat.id).await
}

pub async fn help_for_user(state: &AppState, chat_id: ChatId) -> Result<(), AppError> {
    state
        .bot
        .send_message(chat_id, HELP)
        .reply_markup(ui::main_keyboard())
        .await?;
    Ok(())
}

pub async fn tutorial(state: &AppState, message: &Message) -> Result<(), AppError> {
    tutorial_for_user(state, message.chat.id).await
}

pub async fn tutorial_for_user(state: &AppState, chat_id: ChatId) -> Result<(), AppError> {
    state
        .bot
        .send_message(chat_id, TUTORIAL)
        .reply_markup(ui::main_keyboard())
        .await?;
    Ok(())
}

pub async fn nick(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let value = required_args(args, "/nick <ник>")?;
    change_nickname_for_user(state, &user, message.chat.id, value).await
}

pub async fn tag(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let value = required_args(args, "/tag <тег>")?;
    change_tag_for_user(state, &user, message.chat.id, value).await
}

pub async fn bio(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let value = required_args(args, "/bio <текст>")?;
    change_bio_for_user(state, &user, message.chat.id, value).await
}

pub async fn change_nickname_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    input: &str,
) -> Result<(), AppError> {
    check_profile_rate_limit(state, user.id).await?;
    let value = nicknames::validate_nickname(input)?;
    users::set_nickname(&state.db, user.id, &value).await?;
    state
        .bot
        .send_message(chat_id, format!("Новый ник: {value}"))
        .await?;
    Ok(())
}

pub async fn change_tag_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    input: &str,
) -> Result<(), AppError> {
    check_profile_rate_limit(state, user.id).await?;
    let value = nicknames::validate_tag(input)?;
    users::set_tag(&state.db, user.id, &value).await?;
    state
        .bot
        .send_message(chat_id, format!("Новый тег: @{value}"))
        .await?;
    Ok(())
}

pub async fn change_bio_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    input: &str,
) -> Result<(), AppError> {
    let value = nicknames::validate_bio(input)?;
    users::set_bio(&state.db, user.id, &value).await?;
    state.bot.send_message(chat_id, "Статус обновлён").await?;
    Ok(())
}

async fn check_profile_rate_limit(state: &AppState, user_id: i64) -> Result<(), AppError> {
    let allowed = state
        .limiter
        .allow(
            "profile_change",
            user_id,
            state.config.rate_limit_nick_changes_per_hour,
            Duration::from_secs(60 * 60),
        )
        .await;
    if allowed {
        Ok(())
    } else {
        Err(AppError::RateLimited(
            "Слишком частая смена ника или тега".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::TUTORIAL;

    #[test]
    fn tutorial_covers_main_flows_and_fits_telegram_limit() {
        assert!(TUTORIAL.chars().count() <= 4096);
        for command in ["/search", "/groups", "/post", "/catalog", "/joingroup"] {
            assert!(TUTORIAL.contains(command), "missing {command}");
        }
    }
}
