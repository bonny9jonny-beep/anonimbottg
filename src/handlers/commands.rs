use std::sync::Arc;

use teloxide::{prelude::*, utils::command::BotCommands};

use super::{
    admin, catalog, dialog, ensure_user, group_anon, managed, menu, profile, respond_result, saved,
};
use crate::{error::AppError, state::AppState};

#[derive(BotCommands, Clone, Debug)]
#[command(rename_rule = "lowercase", description = "Анонимный Telegram-бот")]
pub enum Command {
    Start,
    Menu,
    Help,
    Tutorial,
    Profile,
    Nick,
    Tag,
    Bio,
    Search,
    Next,
    Stop,
    Save,
    Saved,
    Open,
    Unsave,
    Alias,
    Block,
    Unblock,
    Group,
    Post,
    Groups,
    Catalog,
    JoinGroup,
    RegisterGroup,
    GroupRequests,
    Cgroup,
    Dm,
    Ban,
    Unban,
    Stats,
    Broadcast,
}

pub async fn command(
    state: Arc<AppState>,
    message: Message,
    command: Command,
) -> Result<(), AppError> {
    if !message.chat.is_private() {
        return Ok(());
    }
    let chat_id = message.chat.id;
    let result = async {
        if let Some(from) = message.from() {
            let user = ensure_user(&state, from).await?;
            state.pending.lock().await.remove(&user.id);
            state.post_drafts.lock().await.remove(&user.id);
        }
        dispatch(&state, &message, command).await
    }
    .await;
    respond_result(&state, chat_id, result).await
}

pub async fn private_message(state: Arc<AppState>, message: Message) -> Result<(), AppError> {
    if managed::migrate_message(&state, &message).await? {
        return Ok(());
    }
    if !message.chat.is_private() {
        return Ok(());
    }
    let chat_id = message.chat.id;
    let result = async {
        let from = message
            .from()
            .ok_or_else(|| AppError::InvalidInput("sender is required".to_owned()))?;
        let user = ensure_user(&state, from).await?;
        if state.pending_action(user.id).await.is_some() {
            return menu::handle_pending(&state, &user, message.chat.id, message.text()).await;
        }
        dialog::route(&state, &user, &message).await
    }
    .await;
    respond_result(&state, chat_id, result).await
}

async fn dispatch(state: &AppState, message: &Message, command: Command) -> Result<(), AppError> {
    let args = super::command_args(message);
    match command {
        Command::Start => profile::start(state, message, args).await,
        Command::Menu => menu::menu_command(state, message).await,
        Command::Help => profile::help(state, message).await,
        Command::Tutorial => profile::tutorial(state, message).await,
        Command::Profile => profile::profile(state, message).await,
        Command::Nick => profile::nick(state, message, args).await,
        Command::Tag => profile::tag(state, message, args).await,
        Command::Bio => profile::bio(state, message, args).await,
        Command::Search => dialog::search(state, message).await,
        Command::Next => dialog::next(state, message).await,
        Command::Stop => dialog::stop(state, message).await,
        Command::Save => dialog::save(state, message).await,
        Command::Saved => saved::list(state, message).await,
        Command::Open => dialog::open_saved(state, message, args).await,
        Command::Unsave => saved::unsave(state, message, args).await,
        Command::Alias => saved::alias(state, message, args).await,
        Command::Block => dialog::block(state, message, args).await,
        Command::Unblock => dialog::unblock(state, message, args).await,
        Command::Group | Command::Post => group_anon::create(state, message, args).await,
        Command::Groups => managed::list(state, message).await,
        Command::Catalog => catalog::list(state, message, args).await,
        Command::JoinGroup => catalog::join(state, message, args).await,
        Command::RegisterGroup => catalog::register(state, message, args).await,
        Command::GroupRequests => catalog::requests(state, message).await,
        Command::Cgroup => catalog::post(state, message, args).await,
        Command::Dm => dm_command(state, message, args).await,
        Command::Ban => admin::ban(state, message, args).await,
        Command::Unban => admin::unban(state, message, args).await,
        Command::Stats => admin::stats(state, message).await,
        Command::Broadcast => admin::broadcast(state, message, args).await,
    }
}

async fn dm_command(
    state: &AppState,
    message: &Message,
    args: Option<&str>,
) -> Result<(), AppError> {
    super::dm_anon::create(state, message, args).await
}
