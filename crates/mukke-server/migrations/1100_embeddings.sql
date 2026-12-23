CREATE TABLE track_embeddings (
  track_id BLOB PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
  content_hash BLOB NOT NULL,
  model TEXT NOT NULL,
  vector BLOB NOT NULL
);
