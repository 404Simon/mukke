UPDATE guest_pins SET revoked_at = unixepoch() * 1000 WHERE revoked_at IS NULL;
DELETE FROM devices WHERE guest_pin_id IS NOT NULL;
