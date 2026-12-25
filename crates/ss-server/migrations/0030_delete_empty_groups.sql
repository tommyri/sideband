-- Delete the group conversations everyone has left (#307). The server now
-- does this when the last member leaves (`db::channels::delete_empty_group`).
-- Only a group (kind 4) without a single member goes, whatever else is
-- stored. The upload cleanup removes the files of the deleted messages.
CREATE TEMP TABLE empty_groups AS
SELECT id FROM channels
WHERE kind = 4 AND deleted_at IS NULL
  AND NOT EXISTS (SELECT 1 FROM channel_members WHERE channel_id = channels.id);

DELETE FROM message_emoji_refs WHERE message_id IN (
    SELECT id FROM messages WHERE channel_id IN (SELECT id FROM empty_groups)
);
DELETE FROM message_reactions WHERE message_id IN (
    SELECT id FROM messages WHERE channel_id IN (SELECT id FROM empty_groups)
);
UPDATE messages SET deleted_at = unixepoch() * 1000
WHERE deleted_at IS NULL AND channel_id IN (SELECT id FROM empty_groups);
UPDATE channels SET deleted_at = unixepoch() * 1000
WHERE id IN (SELECT id FROM empty_groups);

DROP TABLE empty_groups;
