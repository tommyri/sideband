-- Previously cached cards remain usable until refreshed.
ALTER TABLE link_previews ADD COLUMN details TEXT;
