CREATE TABLE previews (
  key TEXT PRIMARY KEY,
  model TEXT NOT NULL,
  vector BLOB NOT NULL
);

CREATE TABLE suggestions (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  source_id TEXT NOT NULL,
  title TEXT NOT NULL,
  artists TEXT NOT NULL,
  album TEXT,
  year INTEGER,
  duration_ms INTEGER,
  thumbnail_url TEXT,
  preview TEXT NOT NULL,
  because BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  status TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'added', 'dismissed')),
  created_at INTEGER NOT NULL,
  UNIQUE (user_id, source_id)
);

CREATE TABLE suggestion_runs (
  user_id BLOB PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  finished_at INTEGER NOT NULL
);
