use std::collections::HashSet;

use teloxide::{
    payloads::SendMessageSetters,
    requests::Requester,
    types::{CallbackQuery, ChatId, Message},
};

use super::{callback_chat_id, ensure_user, group_anon, public_profile, required_args};
use crate::{
    db::{
        catalog::{self, GroupCatalogRow},
        users::{self, UserRow},
    },
    error::AppError,
    services::nicknames,
    state::AppState,
    ui,
};

pub async fn register(
    state: &AppState,
    message: &Message,
    args: Option<&str>,
) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    if !state.config.is_admin(user.telegram_id) {
        return Err(AppError::Forbidden);
    }
    let (chat_id, title, description, invite_link) = parse_registration(required_args(
        args,
        "/registergroup <chat_id> | <title> | <description> | <invite_link>",
    )?)?;
    let group = catalog::register(
        &state.db,
        user.id,
        chat_id,
        &title,
        description.as_deref(),
        invite_link.as_deref(),
    )
    .await?;
    state
        .bot
        .send_message(
            message.chat.id,
            format!(
                "Группа добавлена в каталог\nНазвание: {}\nPublic ID: {}",
                group.title, group.public_id
            ),
        )
        .reply_markup(ui::back_keyboard())
        .await?;
    Ok(())
}

pub async fn list(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    list_for_user(state, &user, message.chat.id, args).await
}

pub async fn list_for_user(
    state: &AppState,
    _user: &UserRow,
    chat_id: ChatId,
    query: Option<&str>,
) -> Result<(), AppError> {
    let groups = catalog::list_active(&state.db, query).await?;
    if groups.is_empty() {
        state
            .bot
            .send_message(chat_id, "Групп не найдено")
            .reply_markup(ui::back_keyboard())
            .await?;
        return Ok(());
    }
    let mut lines = vec!["Каталог групп:".to_owned()];
    for group in groups {
        lines.push(format!(
            "{}\nPublic ID: {}\n{}",
            group.title,
            group.public_id,
            group.description.as_deref().unwrap_or("без описания")
        ));
    }
    state
        .bot
        .send_message(chat_id, lines.join("\n\n"))
        .reply_markup(ui::back_keyboard())
        .await?;
    Ok(())
}

pub async fn join(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let public_id = required_args(args, "/joingroup <public_id>")?;
    join_for_user(state, &user, message.chat.id, public_id).await
}

pub async fn join_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
    public_id: &str,
) -> Result<(), AppError> {
    let group = group_by_public_id(state, public_id).await?;
    if group.created_by_user_id == user.id {
        return Err(AppError::Conflict("Вы управляете этой группой".to_owned()));
    }
    if catalog::is_approved(&state.db, group.id, user.id).await? {
        return Err(AppError::Conflict("Вы уже участник этой группы".to_owned()));
    }
    let request = catalog::create_request(&state.db, group.id, user.id).await?;
    state
        .bot
        .send_message(chat_id, "Заявка на вступление отправлена администратору")
        .await?;
    notify_request_managers(state, &group, user, &request.public_id).await;
    Ok(())
}

pub async fn requests(state: &AppState, message: &Message) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    requests_for_user(state, &user, message.chat.id).await
}

pub async fn requests_for_user(
    state: &AppState,
    user: &UserRow,
    chat_id: ChatId,
) -> Result<(), AppError> {
    let is_admin = state.config.is_admin(user.telegram_id);
    let requests = catalog::list_pending_for_manager(&state.db, user.id, is_admin).await?;
    if requests.is_empty() {
        state
            .bot
            .send_message(chat_id, "Ожидающих заявок нет")
            .reply_markup(ui::back_keyboard())
            .await?;
        return Ok(());
    }

    let mut lines = Vec::new();
    for request in requests {
        let Some(group) = catalog::get_by_id(&state.db, request.group_id).await? else {
            continue;
        };
        let Some(requester) = users::get_by_id(&state.db, request.user_id).await? else {
            continue;
        };
        let profile = public_profile(&requester);
        lines.push(format!(
            "Заявка: {}\nГруппа: {}\nПользователь: {}\nPublic ID: {}",
            request.public_id,
            group.title,
            nicknames::display_name(&profile),
            profile.public_id
        ));
    }
    state
        .bot
        .send_message(chat_id, lines.join("\n\n"))
        .reply_markup(ui::back_keyboard())
        .await?;
    Ok(())
}

pub async fn review_callback(
    state: &AppState,
    query: &CallbackQuery,
    request_public_id: &str,
    approve: bool,
) -> Result<(), AppError> {
    let reviewer = ensure_user(state, &query.from).await?;
    let request = catalog::get_request_by_public_id(&state.db, request_public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group request".to_owned()))?;
    if request.status != "pending" {
        return Err(AppError::Conflict("Заявка уже рассмотрена".to_owned()));
    }
    let group = catalog::get_by_id(&state.db, request.group_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group".to_owned()))?;
    if !can_manage_group(state, &reviewer, &group) {
        return Err(AppError::Forbidden);
    }

    let status = if approve { "approved" } else { "rejected" };
    catalog::set_request_status(&state.db, request.id, status, reviewer.id).await?;
    let requester = users::get_by_id(&state.db, request.user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("requester".to_owned()))?;
    let mut text = format!(
        "Ваша заявка в «{}» {}",
        group.title,
        if approve {
            "одобрена"
        } else {
            "отклонена"
        }
    );
    if approve {
        if let Some(invite_link) = group.invite_link {
            text.push_str(&format!("\nСсылка на группу: {invite_link}"));
        }
    }
    state
        .bot
        .send_message(ChatId(requester.telegram_id), text)
        .await?;
    state
        .bot
        .send_message(
            callback_chat_id(query)?,
            if approve {
                "Заявка одобрена"
            } else {
                "Заявка отклонена"
            },
        )
        .await?;
    Ok(())
}

pub async fn post(state: &AppState, message: &Message, args: Option<&str>) -> Result<(), AppError> {
    let from = message
        .from()
        .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
    let user = ensure_user(state, from).await?;
    let args = required_args(args, "/cgroup <public_id> [nick|anon] текст")?;
    let mut parts = args.splitn(2, |character: char| character.is_whitespace());
    let public_id = parts.next().unwrap_or_default();
    let group = group_by_public_id(state, public_id).await?;
    if !catalog::is_approved(&state.db, group.id, user.id).await?
        && !can_manage_group(state, &user, &group)
    {
        return Err(AppError::Forbidden);
    }
    let options = group_anon::GroupOptions::parse(parts.next())?;
    if options.thread_id.is_some() {
        return Err(AppError::InvalidInput(
            "Topics не поддерживаются для каталог-групп".to_owned(),
        ));
    }
    group_anon::create_catalog_post(
        state,
        &user,
        message.chat.id,
        &group,
        &options.signature_mode,
        &options.body,
    )
    .await
}

fn can_manage_group(state: &AppState, user: &UserRow, group: &GroupCatalogRow) -> bool {
    state.config.is_admin(user.telegram_id) || group.created_by_user_id == user.id
}

async fn group_by_public_id(
    state: &AppState,
    public_id: &str,
) -> Result<GroupCatalogRow, AppError> {
    let group = catalog::get_by_public_id(&state.db, public_id)
        .await?
        .ok_or_else(|| AppError::NotFound("group".to_owned()))?;
    if group.is_active != 1 {
        return Err(AppError::NotFound("group".to_owned()));
    }
    Ok(group)
}

async fn notify_request_managers(
    state: &AppState,
    group: &GroupCatalogRow,
    requester: &UserRow,
    request_public_id: &str,
) {
    let profile = public_profile(requester);
    let text = format!(
        "{} [@{}] хочет присоединиться к «{}»",
        profile.nickname, profile.tag, group.title
    );
    let keyboard = ui::group_request_keyboard(request_public_id);
    let mut recipients = HashSet::new();
    recipients.extend(state.config.admin_ids.iter().copied());
    if let Ok(Some(creator)) = users::get_by_id(&state.db, group.created_by_user_id).await {
        recipients.insert(creator.telegram_id);
    }
    for telegram_id in recipients {
        let _ = state
            .bot
            .send_message(ChatId(telegram_id), &text)
            .reply_markup(keyboard.clone())
            .await;
    }
}

fn parse_registration(
    args: &str,
) -> Result<(i64, String, Option<String>, Option<String>), AppError> {
    let parts: Vec<&str> = args.split('|').map(str::trim).collect();
    if parts.len() < 2 || parts.len() > 4 {
        return Err(AppError::InvalidInput(
            "Использование: /registergroup <chat_id> | <title> | <description> | <invite_link>"
                .to_owned(),
        ));
    }
    let chat_id = parts[0]
        .parse::<i64>()
        .map_err(|_| AppError::InvalidInput("chat_id must be an integer".to_owned()))?;
    let title = parts[1].to_owned();
    if title.is_empty() {
        return Err(AppError::InvalidInput("title is required".to_owned()));
    }
    let description = parts
        .get(2)
        .filter(|value| !value.is_empty())
        .map(|value| (*value).to_owned());
    let invite_link = parts
        .get(3)
        .filter(|value| !value.is_empty())
        .map(|value| (*value).to_owned());
    if let Some(link) = invite_link.as_deref() {
        if !link.starts_with("https://t.me/") {
            return Err(AppError::InvalidInput(
                "invite_link must start with https://t.me/".to_owned(),
            ));
        }
    }
    Ok((chat_id, title, description, invite_link))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_parser_accepts_optional_fields() {
        let parsed = parse_registration("-100123 | Group | Description | https://t.me/+abc");
        assert!(
            matches!(parsed, Ok((chat_id, title, description, link)) if chat_id == -100123 && title == "Group" && description.as_deref() == Some("Description") && link.as_deref() == Some("https://t.me/+abc"))
        );
    }
}
