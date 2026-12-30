-- A server that was never renamed still carries the first migration's default
-- name. Names an operator chose are left alone.
UPDATE server_settings SET value = 'Sideband' WHERE key = 'name' AND value = 'SocialSpeak';
