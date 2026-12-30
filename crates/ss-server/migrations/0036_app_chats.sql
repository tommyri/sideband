-- The chat beside an app (docs/plan/notes/app-data.md#a-chat-behind-the-seal).

-- SQLite can't change a CHECK in place, and a new table would take the rows of
-- every table that points at this one. Only the text of the check changes, as
-- https://www.sqlite.org/lang_altertable.html#otheralter describes.
PRAGMA writable_schema = ON;
UPDATE sqlite_schema
SET sql = replace(sql, 'CHECK (kind IN (0, 1, 2, 3, 4))', 'CHECK (kind IN (0, 1, 2, 3, 4, 5))')
WHERE type = 'table' AND name = 'channels';
PRAGMA writable_schema = RESET;

-- A channel of kind 5 for each round where someone has added something. Its
-- `channel_members` are those who may read it before `opens`. From then on
-- it's everyone who may use the app.
CREATE TABLE app_chats (
    channel_id BLOB PRIMARY KEY NOT NULL CHECK (length(channel_id) = 16) REFERENCES channels (id) ON DELETE CASCADE,
    app_id BLOB NOT NULL CHECK (length(app_id) = 16) REFERENCES apps (id) ON DELETE CASCADE,
    round TEXT NOT NULL,
    opens INTEGER NOT NULL,
    UNIQUE (app_id, round)
) WITHOUT ROWID;

-- The entry a message is about, as JSON: `list`, `id` and `row`.
ALTER TABLE messages ADD COLUMN about TEXT;
