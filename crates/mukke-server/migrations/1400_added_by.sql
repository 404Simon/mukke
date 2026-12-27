ALTER TABLE tracks ADD COLUMN added_by BLOB REFERENCES users(id) ON DELETE SET NULL;
UPDATE tracks SET added_by = (SELECT id FROM users) WHERE (SELECT COUNT(*) FROM users) = 1;
