-- Recovery grants name the generation they were signed at. Revoking any
-- device on the membership advances it, cancelling every outstanding grant,
-- including copies a removed device read before its removal.
ALTER TABLE profile_memberships ADD COLUMN grant_generation INTEGER NOT NULL DEFAULT 0;
