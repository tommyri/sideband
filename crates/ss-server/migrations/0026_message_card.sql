-- The checked card of a bot or webhook post, as the JSON list of its parts
-- (docs/plan/notes/card-format.md). Null without a card.
ALTER TABLE messages ADD COLUMN card TEXT;
