-- Delete the group conversations where only deleted accounts are left (#307).
-- The server now does this when the last other member leaves or has their
-- account deleted (`db::channels::delete_empty_group`). Migration 0030 did it
-- for groups without any members. Only a group (kind 4) goes, and never one
-- with a member whose account still exists, disabled or banned or not. The
-- upload cleanup removes the files of the deleted messages.
CREATE TEMP TABLE abandoned_groups AS
SELECT id FROM channels
WHERE kind = 4 AND deleted_at IS NULL
  AND NOT EXISTS (
    SELECT 1 FROM channel_members m LEFT JOIN users u ON u.id = m.user_id
    WHERE m.channel_id = channels.id AND u.deleted_at IS NULL
  );

DELETE FROM message_emoji_refs WHERE message_id IN (
    SELECT id FROM messages WHERE channel_id IN (SELECT id FROM abandoned_groups)
);
DELETE FROM message_reactions WHERE message_id IN (
    SELECT id FROM messages WHERE channel_id IN (SELECT id FROM abandoned_groups)
);
UPDATE messages SET deleted_at = unixepoch() * 1000
WHERE deleted_at IS NULL AND channel_id IN (SELECT id FROM abandoned_groups);
UPDATE channels SET deleted_at = unixepoch() * 1000
WHERE id IN (SELECT id FROM abandoned_groups);

DROP TABLE abandoned_groups;
