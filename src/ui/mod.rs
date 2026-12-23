use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup};

pub fn main_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Поиск собеседника",
            "menu_search",
        )],
        vec![InlineKeyboardButton::callback("Сохранённые", "menu_saved")],
        vec![
            InlineKeyboardButton::callback("Группы", "menu_groups"),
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
        vec![InlineKeyboardButton::callback("Помощь", "menu_help")],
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

pub fn group_preview_keyboard(public_id: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![InlineKeyboardButton::callback(
            "Отправить в группу",
            format!("group_confirm:{public_id}"),
        )],
        vec![InlineKeyboardButton::callback(
            "Отмена",
            format!("group_cancel:{public_id}"),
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
