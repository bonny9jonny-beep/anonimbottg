use std::collections::HashMap;

use teloxide::Bot;
use tokio::sync::Mutex;

use crate::{config::Config, db::Db, services::moderation::RateLimiter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingAction {
    Nickname,
    Tag,
    Bio,
    GroupAnonymous,
    GroupNickname,
    ManagedThread(String),
}

#[derive(Debug, Clone)]
pub struct PostDraft {
    pub body: String,
    pub signature_mode: Option<String>,
    pub thread_id: Option<i64>,
    pub source_chat_id: Option<i64>,
    pub source_message_id: Option<i64>,
}

pub struct AppState {
    pub bot: Bot,
    pub config: Config,
    pub db: Db,
    pub limiter: RateLimiter,
    pub pending: Mutex<HashMap<i64, PendingAction>>,
    pub post_drafts: Mutex<HashMap<i64, PostDraft>>,
}

impl AppState {
    pub fn new(bot: Bot, config: Config, db: Db) -> Self {
        Self {
            bot,
            config,
            db,
            limiter: RateLimiter::new(),
            pending: Mutex::new(HashMap::new()),
            post_drafts: Mutex::new(HashMap::new()),
        }
    }

    pub async fn set_pending(&self, user_id: i64, action: PendingAction) {
        self.pending.lock().await.insert(user_id, action);
    }

    pub async fn pending_action(&self, user_id: i64) -> Option<PendingAction> {
        self.pending.lock().await.get(&user_id).cloned()
    }

    pub async fn take_pending(&self, user_id: i64) -> Option<PendingAction> {
        self.pending.lock().await.remove(&user_id)
    }

    pub async fn set_post_draft(&self, user_id: i64, draft: PostDraft) {
        self.post_drafts.lock().await.insert(user_id, draft);
    }

    pub async fn take_post_draft(&self, user_id: i64) -> Option<PostDraft> {
        self.post_drafts.lock().await.remove(&user_id)
    }
}
