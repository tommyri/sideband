-- Keep only what a conversation needs to render a retired file. There is
-- deliberately no path or hash here. Downloads and deduplication see only
-- live rows in attachments.
CREATE TABLE retired_attachments (
    id BLOB PRIMARY KEY NOT NULL CHECK (length(id) = 16),
    message_id BLOB NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    mime TEXT NOT NULL,
    size INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    reason TEXT NOT NULL CHECK (reason IN ('expired', 'removed'))
) WITHOUT ROWID;
CREATE INDEX retired_attachments_message ON retired_attachments (message_id);
CREATE INDEX attachments_path ON attachments (storage_path);
CREATE INDEX attachments_uploaded ON attachments (created_at, id) WHERE message_id IS NOT NULL;
CREATE INDEX attachments_size ON attachments (size, id) WHERE message_id IS NOT NULL;
CREATE INDEX attachments_uploader_time ON attachments (uploader_id, created_at);

-- Durable handoff from the transaction to filesystem cleanup. A shared
-- blob is queued only when its last live reference has been retired.
CREATE TABLE pending_attachment_unlinks (
    storage_path TEXT PRIMARY KEY NOT NULL,
    last_attempt INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX pending_unlinks_order ON pending_attachment_unlinks (last_attempt);
CREATE TRIGGER retire_attachment_blob AFTER DELETE ON attachments
WHEN EXISTS (SELECT 1 FROM retired_attachments WHERE id = OLD.id)
 AND NOT EXISTS (SELECT 1 FROM attachments WHERE storage_path = OLD.storage_path)
BEGIN
    INSERT OR IGNORE INTO pending_attachment_unlinks(storage_path) VALUES (OLD.storage_path);
END;

-- The file name is no longer needed once the message itself goes away.
CREATE TRIGGER drop_retired_attachments AFTER UPDATE OF deleted_at ON messages
WHEN NEW.deleted_at IS NOT NULL
BEGIN
    DELETE FROM retired_attachments WHERE message_id = NEW.id;
END;
