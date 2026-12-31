-- Pinned messages (#191). `seq` is the order they were pinned in, whatever the
-- clock did. A pin goes with its message, also when a whole channel's messages
-- are deleted (a soft delete, which no cascade sees).
CREATE TABLE message_pins (
    seq INTEGER PRIMARY KEY,
    message_id BLOB NOT NULL UNIQUE CHECK (length(message_id) = 16) REFERENCES messages (id) ON DELETE CASCADE,
    channel_id BLOB NOT NULL CHECK (length(channel_id) = 16) REFERENCES channels (id),
    pinned_by BLOB NOT NULL CHECK (length(pinned_by) = 16) REFERENCES users (id),
    pinned_at INTEGER NOT NULL
);
CREATE INDEX message_pins_by_channel ON message_pins (channel_id, seq);
CREATE TRIGGER message_pins_delete AFTER UPDATE OF deleted_at ON messages WHEN new.deleted_at IS NOT NULL BEGIN
    DELETE FROM message_pins WHERE message_id = new.id;
END;
