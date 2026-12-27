DROP INDEX changes_entity;
CREATE UNIQUE INDEX changes_entity ON changes(entity, entity_id, COALESCE(user_id, x''));

INSERT INTO changes (entity, entity_id, op, user_id, at)
SELECT 'like', entity_id, 'upsert', user_id, created_at
FROM (
  SELECT kind || ':' ||
         substr(lower(hex(item_id)), 1, 8) || '-' ||
         substr(lower(hex(item_id)), 9, 4) || '-' ||
         substr(lower(hex(item_id)), 13, 4) || '-' ||
         substr(lower(hex(item_id)), 17, 4) || '-' ||
         substr(lower(hex(item_id)), 21, 12) AS entity_id,
         user_id,
         created_at
  FROM likes
) AS liked
WHERE NOT EXISTS (
  SELECT 1 FROM changes c
  WHERE c.entity = 'like' AND c.entity_id = liked.entity_id AND c.user_id = liked.user_id
);
