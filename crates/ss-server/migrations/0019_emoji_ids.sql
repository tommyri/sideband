-- Server-local IDs survive deletion. Only messages own these references.
-- A NULL emoji_id protects an unbound occurrence from later name reuse.
CREATE TABLE message_emoji_refs (
    message_id BLOB NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    start_byte INTEGER NOT NULL CHECK (start_byte >= 0),
    byte_len INTEGER NOT NULL CHECK (byte_len BETWEEN 4 AND 34),
    emoji_id BLOB CHECK (emoji_id IS NULL OR length(emoji_id) = 16),
    PRIMARY KEY (message_id, start_byte)
) WITHOUT ROWID;

-- Unicode keys are unchanged. The Rust migration replaces :name: with
-- c:<ULID> or l:<ULID> and preserves the name for deleted/legacy groups.
ALTER TABLE message_reactions ADD COLUMN custom_name TEXT;
INSERT INTO server_settings(key, value) VALUES ('migration.emoji_ids', 'pending');
