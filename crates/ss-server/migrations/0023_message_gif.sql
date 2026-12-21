-- Store a reference only. Current media and attribution come from Gifbox.
ALTER TABLE messages ADD COLUMN gif_id TEXT CHECK (
    gif_id IS NULL OR (length(gif_id) BETWEEN 1 AND 64 AND gif_id NOT GLOB '*[^A-Za-z0-9_-]*')
);
