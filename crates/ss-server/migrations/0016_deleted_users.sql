-- `ss-server user delete` keeps the users row so messages, channels, bans and
-- audit entries stay attributed, and marks it here. A deleted account has no
-- sessions, roles or profile membership and can never sign in again.
ALTER TABLE users ADD COLUMN deleted_at INTEGER;
