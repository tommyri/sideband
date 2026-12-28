-- Other addresses a page gives for its main image, as a JSON array. Only the
-- server reads them. Cached cards have none until refreshed.
ALTER TABLE link_previews ADD COLUMN alternates TEXT;
