use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use crate::error::AppError;

pub fn simple_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "💬 Найти собеседника",
            "menu_search",
        )],
        vec![InlineKeyboardButton::callback(
            "❤️ Сохранённые",
            "menu_saved",
        )],
        vec![InlineKeyboardButton::callback(
            "📢 Анонимный пост",
            "group_mode_anon",
        )],
        vec![InlineKeyboardButton::callback(
            "ℹ️ Как это работает",
            "menu_tutorial",
        )],
        vec![InlineKeyboardButton::callback(
            "⚙️ Дополнительно",
            "menu_more",
        )],
    ])
}

pub fn main_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Поиск собеседника",
            "menu_search",
        )],
        vec![InlineKeyboardButton::callback("Сохранённые", "menu_saved")],
        vec![InlineKeyboardButton::callback(
            "📢 Мои группы и каналы",
            "menu_groups",
        )],
        vec![
            InlineKeyboardButton::callback("Каталог групп", "menu_catalog"),
            InlineKeyboardButton::callback("Заявки", "menu_group_requests"),
        ],
        vec![InlineKeyboardButton::callback(
            "Групповой пост",
            "menu_group",
        )],
        vec![
            InlineKeyboardButton::callback("Мой профиль", "menu_profile"),
            InlineKeyboardButton::callback("Настройки", "menu_settings"),
        ],
        vec![
            InlineKeyboardButton::callback("Как это работает", "menu_tutorial"),
            InlineKeyboardButton::callback("Помощь", "menu_help"),
        ],
        vec![InlineKeyboardButton::callback(
            "← Простое меню",
            "menu_simple",
        )],
    ])
}

pub fn settings_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Сменить ник",
            "settings_nick",
        )],
        vec![InlineKeyboardButton::callback(
            "Сменить тег",
            "settings_tag",
        )],
        vec![InlineKeyboardButton::callback(
            "Сменить статус",
            "settings_bio",
        )],
        vec![InlineKeyboardButton::callback(
            "Показать Public ID",
            "settings_public_id",
        )],
        vec![InlineKeyboardButton::callback("Назад", "menu_back")],
    ])
}

pub fn group_mode_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Полностью анонимно",
            "group_mode_anon",
        )],
        vec![InlineKeyboardButton::callback(
            "С моим ником",
            "group_mode_nick",
        )],
        vec![InlineKeyboardButton::callback("Отмена", "menu_back")],
    ])
}

pub fn back_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![InlineKeyboardButton::callback(
        "Назад в меню",
        "menu_back",
    )]])
}

pub fn dialog_keyboard(peer_public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("Сохранить", format!("save_request:{peer_public_id}")),
        InlineKeyboardButton::callback("Заблокировать", format!("block_user:{peer_public_id}")),
    ]])
}

pub fn save_request_keyboard(peer_public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("Принять", format!("save_accept:{peer_public_id}")),
        InlineKeyboardButton::callback("Отклонить", format!("save_decline:{peer_public_id}")),
    ]])
}

pub fn group_request_keyboard(request_public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("Одобрить", format!("catalog_approve:{request_public_id}")),
        InlineKeyboardButton::callback("Отклонить", format!("catalog_reject:{request_public_id}")),
    ]])
}

pub fn group_preview_keyboard(
    public_id: &str,
    is_nick: bool,
    allow_dm: bool,
    show_alias: bool,
) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            if is_nick {
                "Подпись: внутренний ник"
            } else {
                "Подпись: полный аноним"
            },
            format!("post_mode:{public_id}:{}", if is_nick { 0 } else { 1 }),
        )],
        vec![InlineKeyboardButton::callback(
            if allow_dm {
                "Кнопка ЛС автору: ВКЛ"
            } else {
                "Кнопка ЛС автору: ВЫКЛ"
            },
            format!("post_dm:{public_id}:{}", if allow_dm { 0 } else { 1 }),
        )],
        vec![InlineKeyboardButton::callback(
            if show_alias {
                "Профиль автора: ник виден"
            } else {
                "Профиль автора: аноним"
            },
            format!("post_alias:{public_id}:{}", if show_alias { 0 } else { 1 }),
        )],
        vec![InlineKeyboardButton::callback(
            "✅ Опубликовать",
            format!("group_confirm:{public_id}"),
        )],
        vec![InlineKeyboardButton::callback(
            "❌ Отмена",
            format!("group_cancel:{public_id}"),
        )],
    ])
}

pub fn managed_settings_keyboard(
    public_id: &str,
    is_nick: bool,
    allow_dm: bool,
) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            if is_nick {
                "🏷 Подпись: внутренний тег"
            } else {
                "🥷 Подпись: полный аноним"
            },
            format!(
                "mc_mode:{public_id}:{}",
                if is_nick { "anon" } else { "nick" }
            ),
        )],
        vec![InlineKeyboardButton::callback(
            if allow_dm {
                "💬 Кнопка ЛС автору: ВКЛ"
            } else {
                "💬 Кнопка ЛС автору: ВЫКЛ"
            },
            format!("mc_dm:{public_id}:{}", if allow_dm { 0 } else { 1 }),
        )],
        vec![InlineKeyboardButton::callback(
            "🧵 Установить тему по умолчанию",
            format!("mc_thread:{public_id}"),
        )],
        vec![InlineKeyboardButton::callback(
            "🔗 Пригласить соавтора",
            format!("mc_invite:{public_id}"),
        )],
        vec![InlineKeyboardButton::callback(
            "🔓 Отвязать чат",
            format!("mc_unbind:{public_id}"),
        )],
        vec![InlineKeyboardButton::callback("← Мои группы", "mc_back")],
    ])
}

pub fn managed_connect_keyboard(
    group_url: &str,
    channel_url: &str,
) -> Result<InlineKeyboardMarkup, AppError> {
    Ok(InlineKeyboardMarkup::new(vec![
        vec![url_button("➕ Подключить группу", group_url)?],
        vec![url_button("➕ Подключить канал", channel_url)?],
        vec![InlineKeyboardButton::callback(
            "Каталог групп",
            "menu_catalog",
        )],
        vec![InlineKeyboardButton::callback("Назад в меню", "menu_back")],
    ]))
}

pub fn managed_invite_keyboard(token: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Отозвать ссылку",
            format!("mc_revoke:{token}"),
        )],
        vec![InlineKeyboardButton::callback("← Мои группы", "mc_back")],
    ])
}

pub fn managed_post_keyboard(public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "✉️ Отправить анонимное сообщение",
            format!("post_contact:{public_id}"),
        )],
        vec![
            InlineKeyboardButton::callback("Сохранить автора", format!("post_save:{public_id}")),
            InlineKeyboardButton::callback("Заблокировать", format!("post_block:{public_id}")),
        ],
        vec![InlineKeyboardButton::callback(
            "Репорт",
            format!("post_report:{public_id}"),
        )],
    ])
}

pub fn group_post_keyboard(public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Ответить в ЛС через бота",
            format!("group_reply:{public_id}"),
        )],
        vec![
            InlineKeyboardButton::callback("Сохранить автора", format!("group_save:{public_id}")),
            InlineKeyboardButton::callback("Репорт", format!("group_report:{public_id}")),
        ],
    ])
}

pub fn managed_group_post_keyboard(
    public_id: &str,
    contact_url: Option<String>,
) -> Result<InlineKeyboardMarkup, AppError> {
    let allow_save = contact_url.is_some();
    let mut rows = Vec::new();
    if let Some(contact_url) = contact_url {
        rows.push(vec![url_button("✉️ Написать автору", &contact_url)?]);
    }
    if allow_save {
        rows.push(vec![InlineKeyboardButton::callback(
            "Сохранить автора",
            format!("group_save:{public_id}"),
        )]);
    }
    rows.push(vec![InlineKeyboardButton::callback(
        "Репорт",
        format!("group_report:{public_id}"),
    )]);
    Ok(InlineKeyboardMarkup::new(rows))
}

pub fn dm_keyboard(token: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Ответить",
            format!("dm_accept:{token}"),
        )],
        vec![
            InlineKeyboardButton::callback("Сохранить", format!("dm_save:{token}")),
            InlineKeyboardButton::callback("Заблокировать", format!("dm_block:{token}")),
        ],
        vec![InlineKeyboardButton::callback(
            "Репорт",
            format!("dm_report:{token}"),
        )],
    ])
}

pub fn dm_request_keyboard(token: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![InlineKeyboardButton::callback(
        "Принять анонимный диалог",
        format!("dm_accept:{token}"),
    )]])
}

fn url_button(text: &str, value: &str) -> Result<InlineKeyboardButton, AppError> {
    let parsed = value
        .parse()
        .map_err(|_| AppError::InvalidInput("invalid Telegram URL".to_owned()))?;
    Ok(InlineKeyboardButton::url(text, parsed))
}

#[cfg(test)]
mod tests {
    use teloxide::types::InlineKeyboardButtonKind;

    use super::simple_keyboard;

    #[test]
    fn simple_keyboard_hides_advanced_actions() {
        let keyboard = simple_keyboard();
        let callbacks = keyboard
            .inline_keyboard
            .iter()
            .flatten()
            .filter_map(|button| match &button.kind {
                InlineKeyboardButtonKind::CallbackData(data) => Some(data.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(callbacks.contains(&"menu_search"));
        assert!(!callbacks.contains(&"menu_groups"));
        assert!(!callbacks.contains(&"menu_catalog"));
        assert!(!callbacks.contains(&"menu_group_requests"));
        assert!(!callbacks.contains(&"settings_nick"));
    }
}
