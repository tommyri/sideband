-- All previously accepted usernames and deletion placeholders are ASCII.
-- New writes supply the Unicode case-folded key alongside the original spelling.
ALTER TABLE users ADD COLUMN username_key TEXT NOT NULL DEFAULT '';
UPDATE users SET username_key = lower(username);
CREATE UNIQUE INDEX users_username_key ON users(username_key);
