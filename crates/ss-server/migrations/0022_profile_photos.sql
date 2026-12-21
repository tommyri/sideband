-- Only normalized profile uploads can become avatars. Deleting an orphan
-- also removes the marker. A removal keeps its revision, so a different
-- computer reconnecting with an older copy cannot republish the picture.
CREATE TABLE profile_photo_uploads (
    attachment_id BLOB PRIMARY KEY NOT NULL REFERENCES attachments (id) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE TABLE profile_photo_versions (
    user_id BLOB PRIMARY KEY NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0)
) WITHOUT ROWID;
