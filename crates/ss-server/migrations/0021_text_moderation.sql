-- An upgrade leaves every room unrestricted and every role unchanged.
ALTER TABLE channels ADD COLUMN slow_mode_seconds INTEGER NOT NULL DEFAULT 0
    CHECK (slow_mode_seconds IN (0, 5, 10, 30, 60, 300));

CREATE TABLE member_timeouts (
    user_id BLOB PRIMARY KEY NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL,
    reason TEXT
) WITHOUT ROWID;

-- The latest accepted message determines the wait, even after a soft delete.
-- Keep author_id first so existing author lookups use the same index.
CREATE INDEX messages_author_channel_time ON messages (author_id, channel_id, created_at DESC);
DROP INDEX messages_author_id;
