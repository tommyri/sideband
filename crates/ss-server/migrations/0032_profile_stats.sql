-- A member's own stats, encrypted on their computers. One part is one computer's
-- month under a hashed name. Parts live and go with the member's profile copy.
CREATE TABLE profile_stats_parts (
    user_id BLOB NOT NULL REFERENCES profile_sync_copies(user_id) ON DELETE CASCADE,
    name BLOB NOT NULL CHECK (length(name) = 32),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    ciphertext BLOB NOT NULL CHECK (length(ciphertext) BETWEEN 4096 AND 524288),
    PRIMARY KEY (user_id, name)
);
