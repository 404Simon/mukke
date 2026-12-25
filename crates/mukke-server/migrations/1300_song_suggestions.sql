CREATE TABLE all_suggestions (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  seed_id BLOB REFERENCES tracks(id) ON DELETE CASCADE,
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
  created_at INTEGER NOT NULL
);
INSERT INTO all_suggestions
  SELECT id, user_id, NULL, source_id, title, artists, album, year, duration_ms, thumbnail_url,
         preview, because, position, status, created_at
  FROM suggestions;
DROP TABLE suggestions;
ALTER TABLE all_suggestions RENAME TO suggestions;
CREATE UNIQUE INDEX suggestions_once ON suggestions (user_id, COALESCE(seed_id, x''), source_id);

CREATE TABLE all_suggestion_runs (
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  seed_id BLOB REFERENCES tracks(id) ON DELETE CASCADE,
  finished_at INTEGER NOT NULL
);
INSERT INTO all_suggestion_runs SELECT user_id, NULL, finished_at FROM suggestion_runs;
DROP TABLE suggestion_runs;
ALTER TABLE all_suggestion_runs RENAME TO suggestion_runs;
CREATE UNIQUE INDEX suggestion_runs_once ON suggestion_runs (user_id, COALESCE(seed_id, x''));
