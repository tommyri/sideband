-- The message a webhook's post ID made, so a repeat can return it (#305).
-- NULL for a post that joined a group.
ALTER TABLE webhook_post_ids ADD COLUMN message_id BLOB REFERENCES messages (id) ON DELETE SET NULL;
