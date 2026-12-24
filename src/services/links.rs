use teloxide::requests::Requester;

use crate::{error::AppError, state::AppState};

pub async fn bot_username(state: &AppState) -> Result<String, AppError> {
    let me = state.bot.get_me().await?;
    me.username
        .clone()
        .ok_or_else(|| AppError::Config("bot username is required for deep links".to_owned()))
}

pub fn start_link(username: &str, payload: &str) -> String {
    format!("https://t.me/{username}?start={payload}")
}

pub fn query_link(username: &str, query: &str) -> String {
    format!("https://t.me/{username}?{query}")
}

pub async fn start_link_for_state(state: &AppState, payload: &str) -> Result<String, AppError> {
    let username = bot_username(state).await?;
    Ok(start_link(&username, payload))
}

pub async fn connect_links_for_state(state: &AppState) -> Result<(String, String), AppError> {
    let username = bot_username(state).await?;
    let group = query_link(
        &username,
        "startgroup=bind&admin=post_messages+delete_messages",
    );
    let channel = query_link(
        &username,
        "startchannel=bind&admin=post_messages+delete_messages",
    );
    Ok((group, channel))
}
