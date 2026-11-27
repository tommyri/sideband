-- Historical creators keep their existing role permissions. Managers can appoint
-- an administrator on any existing room after the upgrade.
CREATE TABLE channel_admins (
    channel_id BLOB NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (channel_id, user_id)
);
