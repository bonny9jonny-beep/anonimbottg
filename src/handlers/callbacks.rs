use std::sync::Arc;

use teloxide::prelude::*;

use super::{
    callback_arg, callback_chat_id, catalog, dialog, dm_anon, group_anon, managed, menu,
    respond_result, saved,
};
use crate::{error::AppError, state::AppState};

pub async fn callback(state: Arc<AppState>, query: CallbackQuery) -> Result<(), AppError> {
    state.bot.answer_callback_query(query.id.clone()).await?;
    let chat_id = callback_chat_id(&query)?;
    let result = dispatch(&state, &query).await;
    respond_result(&state, chat_id, result).await
}

async fn dispatch(state: &AppState, query: &CallbackQuery) -> Result<(), AppError> {
    if let Some(request_id) = callback_arg(query, "catalog_approve:") {
        return catalog::review_callback(state, query, request_id, true).await;
    }
    if let Some(request_id) = callback_arg(query, "catalog_reject:") {
        return catalog::review_callback(state, query, request_id, false).await;
    }
    if let Some(data) = query.data.as_deref() {
        if let Some(public_id) = data.strip_prefix("post_pick:") {
            return group_anon::select_chat_callback(state, query, public_id).await;
        }
        if data == "post_draft_cancel" {
            return group_anon::cancel_draft_callback(state, query).await;
        }
        if let Some(rest) = data.strip_prefix("post_mode:") {
            let (public_id, value) = rest
                .split_once(':')
                .ok_or_else(|| AppError::InvalidInput("invalid callback data".to_owned()))?;
            let is_nick = parse_callback_flag(value)?;
            return group_anon::preview_toggle_callback(
                state,
                query,
                public_id,
                group_anon::PreviewToggle::Signature(is_nick),
            )
            .await;
        }
        if let Some(rest) = data.strip_prefix("post_dm:") {
            let (public_id, value) = rest
                .split_once(':')
                .ok_or_else(|| AppError::InvalidInput("invalid callback data".to_owned()))?;
            let allowed = parse_callback_flag(value)?;
            return group_anon::preview_toggle_callback(
                state,
                query,
                public_id,
                group_anon::PreviewToggle::DirectMessage(allowed),
            )
            .await;
        }
        if let Some(rest) = data.strip_prefix("post_alias:") {
            let (public_id, value) = rest
                .split_once(':')
                .ok_or_else(|| AppError::InvalidInput("invalid callback data".to_owned()))?;
            let show = parse_callback_flag(value)?;
            return group_anon::preview_toggle_callback(
                state,
                query,
                public_id,
                group_anon::PreviewToggle::Alias(show),
            )
            .await;
        }
        if data.starts_with("mc_") || data.starts_with("post_") {
            return managed::callback(state, query).await;
        }
        if data.starts_with("menu_")
            || data.starts_with("settings_")
            || data.starts_with("group_mode_")
        {
            return menu::callback(state, query).await;
        }
    }
    if let Some(public_id) = callback_arg(query, "save_request:") {
        return saved::save_request_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "save_accept:") {
        return saved::accept_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "save_decline:") {
        return saved::decline_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "block_user:") {
        return dialog::block_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "group_confirm:") {
        return group_anon::confirm_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "group_cancel:") {
        return group_anon::cancel_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "group_reply:") {
        return group_anon::reply_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "group_save:") {
        return group_anon::save_callback(state, query, public_id).await;
    }
    if let Some(public_id) = callback_arg(query, "group_report:") {
        return group_anon::report_callback(state, query, public_id).await;
    }
    if let Some(token) = callback_arg(query, "dm_accept:") {
        return dm_anon::accept_callback(state, query, token).await;
    }
    if let Some(token) = callback_arg(query, "dm_save:") {
        return dm_anon::save_callback(state, query, token).await;
    }
    if let Some(token) = callback_arg(query, "dm_block:") {
        return dm_anon::block_callback(state, query, token).await;
    }
    if let Some(token) = callback_arg(query, "dm_report:") {
        return dm_anon::report_callback(state, query, token).await;
    }
    Ok(())
}

fn parse_callback_flag(value: &str) -> Result<bool, AppError> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(AppError::InvalidInput("invalid callback value".to_owned())),
    }
}
