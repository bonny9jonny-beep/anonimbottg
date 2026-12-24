CREATE TABLE group_catalog (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    public_id         TEXT NOT NULL UNIQUE,
    telegram_chat_id  BIGINT NOT NULL UNIQUE,
    title             TEXT NOT NULL,
    description       TEXT,
    invite_link       TEXT,
    created_by_user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    is_active         INTEGER NOT NULL DEFAULT 1,
    created_at        TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_group_catalog_active ON group_catalog(is_active, title);
CREATE INDEX idx_group_catalog_creator ON group_catalog(created_by_user_id);

CREATE TABLE group_join_requests (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    public_id          TEXT NOT NULL UNIQUE,
    group_id           INTEGER NOT NULL REFERENCES group_catalog(id) ON DELETE CASCADE,
    user_id            INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status             TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected')),
    created_at         TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    reviewed_at        TIMESTAMP,
    reviewed_by_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    UNIQUE (group_id, user_id)
);

CREATE INDEX idx_group_requests_group ON group_join_requests(group_id, status);
CREATE INDEX idx_group_requests_user ON group_join_requests(user_id, status);
CREATE INDEX idx_group_requests_pending ON group_join_requests(status, created_at);

ALTER TABLE group_posts ADD COLUMN catalog_group_id INTEGER REFERENCES group_catalog(id) ON DELETE SET NULL;
CREATE INDEX idx_group_posts_catalog ON group_posts(catalog_group_id, status);
