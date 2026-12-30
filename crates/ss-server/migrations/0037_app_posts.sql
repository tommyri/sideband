-- What an app posts in chat (docs/plan/notes/app-data.md#a-post-when-its-done).

-- Where it posts, chosen by whoever manages it. A round that closed before
-- `posts_since` gets no post.
ALTER TABLE apps ADD COLUMN post_channel BLOB CHECK (post_channel IS NULL OR length(post_channel) = 16) REFERENCES channels (id);
ALTER TABLE apps ADD COLUMN posts_since INTEGER NOT NULL DEFAULT 0;

-- The rounds that have had their post, so that each gets one, also when
-- someone deletes it.
CREATE TABLE app_posts (
    app_id BLOB NOT NULL CHECK (length(app_id) = 16) REFERENCES apps (id) ON DELETE CASCADE,
    round TEXT NOT NULL,
    PRIMARY KEY (app_id, round)
) WITHOUT ROWID;

-- The app and the round that a message shows, as JSON: `app` and `round`.
ALTER TABLE messages ADD COLUMN app_post TEXT;
