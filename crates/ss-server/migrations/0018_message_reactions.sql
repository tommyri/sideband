-- Message reactions (#79, T-123). One row per member, message and emoji.
-- `emoji` is a Unicode emoji with every U+FE0F removed, or a custom emoji's
-- lowercase name as `:name:`, so a reaction outlives the custom emoji it
-- names. Rows go with their message: deleting a message (a soft delete)
-- deletes them in the same transaction, and the cascade covers a hard
-- delete. A member who leaves keeps their rows.
CREATE TABLE message_reactions (
    message_id BLOB NOT NULL CHECK (length(message_id) = 16) REFERENCES messages (id) ON DELETE CASCADE,
    user_id BLOB NOT NULL CHECK (length(user_id) = 16) REFERENCES users (id),
    emoji TEXT NOT NULL CHECK (length(emoji) BETWEEN 1 AND 64),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (message_id, user_id, emoji)
) WITHOUT ROWID;

-- Per-emoji counts, first-added order and the who-reacted pages.
CREATE INDEX message_reactions_by_emoji
    ON message_reactions (message_id, emoji, created_at, user_id);

-- The adjustable limits, clamped to the operator's ceilings in config.toml
-- when read.
INSERT OR IGNORE INTO server_settings (key, value)
VALUES
    ('reaction_max_emoji', '50'),
    ('reaction_max_per_member', '23');

-- ADD_REACTIONS (bit 22) joins @everyone on every server, so existing
-- servers get reactions without an admin step. A channel override can still
-- deny it, or grant it where sending is denied.
UPDATE roles
SET permissions = permissions | 4194304
WHERE id = X'00000000000000000000000000000001';
