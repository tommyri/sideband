-- A webhook post a manager sent from the settings to try it out. Clients mark
-- it for everyone.
ALTER TABLE messages ADD COLUMN is_test INTEGER NOT NULL DEFAULT 0;
