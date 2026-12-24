use teloxide::{
    payloads::SendMessageSetters,
    requests::Requester,
    types::{CallbackQuery, ChatId, Message},
};

use super::{
    callback_chat_id, catalog, dialog, ensure_user, group_anon, managed, profile, public_profile,
    saved,
};
use crate::{
    db::users::UserRow,
    error::AppError,
    services::nicknames,
    state::{AppState, PendingAction},
    ui,
};

pub async fn menu_command(state: &AppState, message: &Message) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    state.pending.lock().await.remove(&user.id);
    state.post_drafts.lock().await.remove(&user.id);
    show_simple(state, message.chat.id).await
}

pub async fn show_simple(state: &AppState, chat_id: ChatId) -> Result<(), AppError> {
    state
        .bot
        .send_message(chat_id, "Главное меню\nЧто сделать?")
        .reply_markup(ui::simple_keyboard())
        .await?;
    Ok(())
}

pub async fn show_main(state: &AppState, user: &UserRow, chat_id: ChatId) -> Result<(), AppError> {
    let profile = public_profile(user);
    let text = format!(
        "Главное меню\nВы: {}\nВыберите действие:",
        nicknames::display_name(&profile)
    );
    state
        .bot
        .send_message(chat_id, text)
        .reply_markup(ui::main_keyboard())
        .await?;
    Ok(())
}

pub async fn show_settings(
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
        "Настройки\nНик: {}\nТег: @{}\nСтатус: {}",
        profile.nickname, profile.tag, bio
    );
    state
        .bot
        .send_message(chat_id, text)
        .reply_markup(ui::settings_keyboard())
        .await?;
    Ok(())
}

pub async fn callback(state: &AppState, query: &CallbackQuery) -> Result<(), AppError> {
    let user = ensure_user(state, &query.from).await?;
    let chat_id = callback_chat_id(query)?;
    let Some(data) = query.data.as_deref() else {
        return Ok(());
    };

    match data {
        "menu_back" | "menu_simple" => show_simple(state, chat_id).await,
        "menu_more" => show_main(state, &user, chat_id).await,
        "menu_search" => dialog::search_for_user(state, &user, chat_id).await,
        "menu_saved" => saved::list_for_user(state, &user, chat_id).await,
        "menu_groups" => managed::list_for_user(state, &user, chat_id).await,
        "menu_catalog" => catalog::list_for_user(state, &user, chat_id, None).await,
        "menu_group_requests" => catalog::requests_for_user(state, &user, chat_id).await,
        "menu_profile" => profile::profile_for_user(state, &user, chat_id).await,
        "menu_settings" => show_settings(state, &user, chat_id).await,
        "menu_help" => profile::help_for_user(state, chat_id).await,
        "menu_tutorial" => profile::tutorial_for_user(state, chat_id).await,
        "menu_group" => {
            state
                .bot
                .send_message(chat_id, "Выберите режим подписи группового поста:")
                .reply_markup(ui::group_mode_keyboard())
                .await?;
            Ok(())
        }
        "group_mode_anon" => {
            state
                .set_pending(user.id, PendingAction::GroupAnonymous)
                .await;
            state
                .bot
                .send_message(chat_id, "Напишите текст группового поста:")
                .await?;
            Ok(())
        }
        "group_mode_nick" => {
            state
                .set_pending(user.id, PendingAction::GroupNickname)
                .await;
            state
                .bot
                .send_message(chat_id, "Напишите текст группового поста:")
                .await?;
            Ok(())
        }
        "settings_nick" => {
            state.set_pending(user.id, PendingAction::Nickname).await;
            state
                .bot
                .send_message(chat_id, "Напишите новый ник (3–24 символа):")
                .await?;
            Ok(())
        }
        "settings_tag" => {
            state.set_pending(user.id, PendingAction::Tag).await;
            state
                .bot
                .send_message(chat_id, "Напишите новый тег (3–24 символа):")
                .await?;
            Ok(())
        }
        "settings_bio" => {
            state.set_pending(user.id, PendingAction::Bio).await;
            state
                .bot
                .send_message(chat_id, "Напишите новый статус (до 160 символов):")
                .await?;
            Ok(())
        }
        "settings_public_id" => {
            let profile = public_profile(&user);
            state
                .bot
                .send_message(chat_id, format!("Public ID: {}", profile.public_id))
                .reply_markup(ui::back_keyboard())
                .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

pub async fn handle_pending(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    text: Option<&str>,
) -> Result<(), AppError> {
    let Some(action) = state.take_pending(user.id).await else {
        return Ok(());
    };
    let text = text.ok_or_else(|| {
        AppError::InvalidInput("Для этого действия нужно текстовое сообщение".to_owned())
    })?;

    match action {
        PendingAction::Nickname => {
            profile::change_nickname_for_user(state, user, chat_id, text).await?;
            show_main(state, user, chat_id).await
        }
        PendingAction::Tag => {
            profile::change_tag_for_user(state, user, chat_id, text).await?;
            show_main(state, user, chat_id).await
        }
        PendingAction::Bio => {
            profile::change_bio_for_user(state, user, chat_id, text).await?;
            show_main(state, user, chat_id).await
        }
        PendingAction::GroupAnonymous => {
            group_anon::create_menu_post(state, user, chat_id, "anonymous", text).await
        }
        PendingAction::GroupNickname => {
            group_anon::create_menu_post(state, user, chat_id, "nick", text).await
        }
        PendingAction::ManagedThread(public_id) => {
            managed::set_thread_from_text(state, user, chat_id, &public_id, text).await
        }
    }
}
