-- Groups and topics in bot and webhook posts (#238,
-- docs/plan/notes/groups-and-topics.md).

-- What members can follow. `sender_id` is a webhook or a bot account, and
-- `key` the sender's own ID for the topic, or its name without one.
CREATE TABLE topics (
    id BLOB PRIMARY KEY NOT NULL CHECK (length(id) = 16),
    channel_id BLOB NOT NULL CHECK (length(channel_id) = 16) REFERENCES channels (id) ON DELETE CASCADE,
    sender_id BLOB NOT NULL CHECK (length(sender_id) = 16),
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    UNIQUE (channel_id, sender_id, key)
);

-- Private to each member. No answer or event may tell anyone else.
CREATE TABLE topic_followers (
    user_id BLOB NOT NULL CHECK (length(user_id) = 16) REFERENCES users (id) ON DELETE CASCADE,
    topic_id BLOB NOT NULL CHECK (length(topic_id) = 16) REFERENCES topics (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, topic_id)
) WITHOUT ROWID;

CREATE INDEX topic_followers_by_topic ON topic_followers (topic_id);

-- Who followed the topic when a message was posted. It counts as a mention
-- for them, whatever they follow later.
CREATE TABLE message_followers (
    message_id BLOB NOT NULL CHECK (length(message_id) = 16) REFERENCES messages (id) ON DELETE CASCADE,
    user_id BLOB NOT NULL CHECK (length(user_id) = 16) REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, user_id)
) WITHOUT ROWID;

CREATE INDEX message_followers_by_user ON message_followers (user_id, message_id);

ALTER TABLE messages ADD COLUMN topic_id BLOB REFERENCES topics (id) ON DELETE SET NULL;
-- The posts a message stands for: JSON with `count`, `label` and `lines`.
ALTER TABLE messages ADD COLUMN post_group TEXT;

-- IDs a webhook has used, so a script that runs again posts nothing twice.
CREATE TABLE webhook_post_ids (
    webhook_id BLOB NOT NULL CHECK (length(webhook_id) = 16) REFERENCES webhooks (id) ON DELETE CASCADE,
    post_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (webhook_id, post_id)
) WITHOUT ROWID;

CREATE INDEX webhook_post_ids_by_age ON webhook_post_ids (created_at);

-- Posts that wait to go out as one. `post` is what the newest one says, as
-- JSON. A closed group takes no more posts and goes out as soon as it may.
CREATE TABLE waiting_groups (
    id BLOB PRIMARY KEY NOT NULL CHECK (length(id) = 16),
    webhook_id BLOB NOT NULL CHECK (length(webhook_id) = 16) REFERENCES webhooks (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    post TEXT NOT NULL,
    posts INTEGER NOT NULL,
    first_at INTEGER NOT NULL,
    post_at INTEGER NOT NULL,
    closed INTEGER NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX waiting_groups_open ON waiting_groups (webhook_id, key) WHERE closed = 0;
CREATE INDEX waiting_groups_by_time ON waiting_groups (post_at);

CREATE TABLE waiting_lines (
    group_id BLOB NOT NULL CHECK (length(group_id) = 16) REFERENCES waiting_groups (id) ON DELETE CASCADE,
    place INTEGER NOT NULL,
    line TEXT NOT NULL,
    PRIMARY KEY (group_id, place)
) WITHOUT ROWID;
