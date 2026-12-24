CREATE TABLE managed_chats (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    public_id         TEXT NOT NULL UNIQUE,
    chat_id           BIGINT NOT NULL UNIQUE,
    chat_type         TEXT NOT NULL CHECK (chat_type IN ('group', 'supergroup', 'channel')),
    title             TEXT NOT NULL,
    owner_user_id     BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    default_thread_id INTEGER,
    default_mode      TEXT NOT NULL DEFAULT 'nick' CHECK (default_mode IN ('nick', 'anon')),
    allow_post_dm     INTEGER NOT NULL DEFAULT 1,
    is_active         INTEGER NOT NULL DEFAULT 1,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_managed_chats_owner ON managed_chats(owner_user_id, is_active);
CREATE INDEX idx_managed_chats_active ON managed_chats(is_active, title);

CREATE TABLE chat_members_access (
    chat_ref_id INTEGER NOT NULL REFERENCES managed_chats(id) ON DELETE CASCADE,
    user_id     BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK (role IN ('owner', 'poster')),
    created_at  TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (chat_ref_id, user_id)
);

CREATE INDEX idx_chat_members_access_user ON chat_members_access(user_id, chat_ref_id);

CREATE TABLE chat_join_invites (
    token              TEXT PRIMARY KEY,
    chat_ref_id        INTEGER NOT NULL REFERENCES managed_chats(id) ON DELETE CASCADE,
    created_by_user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    used_by_user_id    BIGINT REFERENCES users(id) ON DELETE SET NULL,
    status             TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'used', 'revoked')),
    created_at         TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    used_at            TIMESTAMP
);

CREATE INDEX idx_chat_join_invites_chat ON chat_join_invites(chat_ref_id, status);

ALTER TABLE users ADD COLUMN active_managed_chat_id BIGINT REFERENCES managed_chats(id) ON DELETE SET NULL;

ALTER TABLE group_posts ADD COLUMN post_public_id TEXT NOT NULL DEFAULT '';
ALTER TABLE group_posts ADD COLUMN author_user_id BIGINT REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE group_posts ADD COLUMN managed_chat_id BIGINT REFERENCES managed_chats(id) ON DELETE SET NULL;
ALTER TABLE group_posts ADD COLUMN show_alias INTEGER NOT NULL DEFAULT 1;
ALTER TABLE group_posts ADD COLUMN allow_dm INTEGER NOT NULL DEFAULT 1;

UPDATE group_posts
SET post_public_id = public_id,
    author_user_id = author_id;

CREATE UNIQUE INDEX idx_group_posts_post_public_id ON group_posts(post_public_id);
CREATE INDEX IF NOT EXISTS idx_group_posts_author ON group_posts(author_id, created_at);
CREATE INDEX IF NOT EXISTS idx_group_posts_message ON group_posts(target_chat_id, group_message_id);
CREATE INDEX idx_group_posts_managed_chat ON group_posts(managed_chat_id, status);
