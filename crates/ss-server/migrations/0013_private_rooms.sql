-- A missing marker keeps all existing guild channels open.
CREATE TABLE private_rooms (
    channel_id BLOB PRIMARY KEY NOT NULL REFERENCES channels(id) ON DELETE CASCADE
);
CREATE TABLE room_invitations (
    channel_id BLOB NOT NULL REFERENCES private_rooms(channel_id) ON DELETE CASCADE,
    user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (channel_id, user_id)
);
