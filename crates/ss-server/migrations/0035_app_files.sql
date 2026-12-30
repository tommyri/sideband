-- Installing, updating and removing apps (#87, docs/plan/notes/app-file.md).

-- `revision` counts changes to who can use the app and to its file. Members
-- may know it. A removed app keeps its data until it is deleted for good.
ALTER TABLE apps ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
ALTER TABLE apps ADD COLUMN removed_at INTEGER;

CREATE INDEX apps_removed ON apps (removed_at) WHERE removed_at IS NOT NULL;

-- The file as the author signed it. `author_key` and `name_id` say which app it
-- is on every server. `places` has commas between them. The file is last, so
-- reading the rest doesn't read it.
CREATE TABLE app_files (
    app_id BLOB PRIMARY KEY NOT NULL CHECK (length(app_id) = 16) REFERENCES apps (id) ON DELETE CASCADE,
    author_key BLOB NOT NULL CHECK (length(author_key) = 32),
    name_id TEXT NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    author TEXT NOT NULL,
    places TEXT NOT NULL,
    hash BLOB NOT NULL CHECK (length(hash) = 32),
    size INTEGER NOT NULL,
    file BLOB NOT NULL,
    UNIQUE (author_key, name_id)
);
