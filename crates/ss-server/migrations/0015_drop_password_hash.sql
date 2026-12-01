-- Password accounts were removed. Every human member signs in with a profile
-- device key (0009) and every bot with a bot token (0008), so the hash column
-- is dead. No account, message or session row is deleted; an account that
-- only ever had a password keeps its history and can no longer sign in until
-- an operator removes it with `ss-server user delete`.
ALTER TABLE users DROP COLUMN password_hash;
