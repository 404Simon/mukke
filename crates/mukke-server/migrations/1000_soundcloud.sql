CREATE TABLE soundcloud_accounts (
  user_id BLOB PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  profile TEXT NOT NULL,
  synced_at INTEGER NOT NULL,
  error TEXT
);

CREATE TABLE soundcloud_likes (
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  soundcloud_id TEXT NOT NULL,
  url TEXT NOT NULL,
  title TEXT NOT NULL,
  liked_at INTEGER NOT NULL,
  status TEXT NOT NULL DEFAULT 'waiting' CHECK (status IN ('waiting', 'imported', 'failed')),
  attempts INTEGER NOT NULL DEFAULT 0,
  retry_at INTEGER NOT NULL DEFAULT 0,
  error TEXT,
  track_id BLOB REFERENCES tracks(id) ON DELETE SET NULL,
  PRIMARY KEY (user_id, soundcloud_id)
);
CREATE INDEX soundcloud_likes_waiting ON soundcloud_likes(status, retry_at);
