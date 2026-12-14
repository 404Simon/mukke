CREATE TRIGGER tracks_delete_playlist_item_changes
BEFORE DELETE ON tracks
BEGIN
  INSERT OR REPLACE INTO changes (entity, entity_id, op, user_id, at)
  SELECT 'playlistItem',
         substr(lower(hex(pi.id)), 1, 8) || '-' ||
         substr(lower(hex(pi.id)), 9, 4) || '-' ||
         substr(lower(hex(pi.id)), 13, 4) || '-' ||
         substr(lower(hex(pi.id)), 17, 4) || '-' ||
         substr(lower(hex(pi.id)), 21, 12),
         'delete',
         p.owner_id,
         CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
  FROM playlist_items pi
  JOIN playlists p ON p.id = pi.playlist_id
  WHERE pi.track_id = OLD.id;
END;
