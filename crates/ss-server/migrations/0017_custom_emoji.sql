-- Custom emoji (#78, T-120). Each emoji's image is an attachment row that no
-- message, avatar or icon may use; removing the emoji deletes both rows.
-- Names are stored lowercase. Width, height, size and media type come from
-- the attachment.
CREATE TABLE custom_emoji (
    id BLOB PRIMARY KEY NOT NULL CHECK (length(id) = 16),
    name TEXT NOT NULL UNIQUE,
    attachment_id BLOB NOT NULL UNIQUE CHECK (length(attachment_id) = 16) REFERENCES attachments (id),
    created_by BLOB NOT NULL CHECK (length(created_by) = 16) REFERENCES users (id),
    created_at INTEGER NOT NULL,
    animated INTEGER NOT NULL DEFAULT 0 CHECK (animated IN (0, 1))
);

-- A removed name is held for 30 days: only MANAGE_EMOJI may add an emoji
-- under it until then.
CREATE TABLE custom_emoji_removed (
    name TEXT PRIMARY KEY NOT NULL,
    removed_at INTEGER NOT NULL,
    removed_by BLOB CHECK (removed_by IS NULL OR length(removed_by) = 16) REFERENCES users (id)
);

-- The adjustable limits, clamped to the operator's ceilings in config.toml
-- when read. The revision marker changes on every add and remove; a random
-- value, so a restored backup cannot repeat one a client already trusts.
INSERT OR IGNORE INTO server_settings (key, value)
VALUES
    ('emoji_max_bytes', '131072'),
    ('emoji_max_frames', '50'),
    ('emoji_max_count', '1000'),
    ('emoji_adds_per_window', '30'),
    ('emoji_revision', lower(hex(randomblob(16))));

-- CREATE_EMOJI (bit 20) joins @everyone where it may attach files
-- (ATTACH_FILES, bit 11). A fresh database seeded by 0001 always does; an
-- upgraded server that stopped members posting images keeps that choice.
UPDATE roles
SET permissions = permissions | 1048576
WHERE id = X'00000000000000000000000000000001'
  AND (permissions & 2048) != 0;
