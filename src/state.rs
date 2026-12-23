use std::collections::HashMap;

use teloxide::Bot;
use tokio::sync::Mutex;

use crate::{config::Config, db::Db, services::moderation::RateLimiter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAction {
    Nickname,
    Tag,
    Bio,
    GroupAnonymous,
    GroupNickname,
}

pub struct AppState {
    pub bot: Bot,
    pub config: Config,
    pub db: Db,
    pub limiter: RateLimiter,
    pub pending: Mutex<HashMap<i64, PendingAction>>,
}

impl AppState {
    pub fn new(bot: Bot, config: Config, db: Db) -> Self {
        Self {
            bot,
            config,
            db,
            limiter: RateLimiter::new(),
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub async fn set_pending(&self, user_id: i64, action: PendingAction) {
        self.pending.lock().await.insert(user_id, action);
    }

    pub async fn pending_action(&self, user_id: i64) -> Option<PendingAction> {
        self.pending.lock().await.get(&user_id).copied()
    }

    pub async fn take_pending(&self, user_id: i64) -> Option<PendingAction> {
        self.pending.lock().await.remove(&user_id)
    }
}
