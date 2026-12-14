CREATE TABLE users (
  id BLOB PRIMARY KEY,
  username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'user')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE guest_pins (
  id BLOB PRIMARY KEY,
  label TEXT NOT NULL,
  pin_hash TEXT NOT NULL,
  pin_lookup BLOB NOT NULL UNIQUE,
  created_by BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER,
  revoked_at INTEGER,
  created_at INTEGER NOT NULL
);

CREATE TABLE devices (
  id BLOB PRIMARY KEY,
  user_id BLOB REFERENCES users(id) ON DELETE CASCADE,
  guest_pin_id BLOB REFERENCES guest_pins(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  client TEXT NOT NULL CHECK (client IN ('web', 'desktop', 'android')),
  token_hash BLOB NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  expires_at INTEGER,
  CHECK ((user_id IS NULL) <> (guest_pin_id IS NULL))
);

CREATE TABLE artwork (
  id BLOB PRIMARY KEY,
  hash BLOB NOT NULL UNIQUE,
  mime TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE artists (
  id BLOB PRIMARY KEY,
  name TEXT NOT NULL,
  sort_name TEXT NOT NULL,
  match_key TEXT NOT NULL UNIQUE,
  mbid TEXT,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE albums (
  id BLOB PRIMARY KEY,
  title TEXT NOT NULL,
  sort_title TEXT NOT NULL,
  artist_id BLOB NOT NULL REFERENCES artists(id),
  year INTEGER,
  release_type TEXT,
  match_key TEXT NOT NULL UNIQUE,
  mbid TEXT,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE tracks (
  id BLOB PRIMARY KEY,
  album_id BLOB NOT NULL REFERENCES albums(id),
  title TEXT NOT NULL,
  sort_title TEXT NOT NULL,
  disc_no INTEGER NOT NULL DEFAULT 1,
  track_no INTEGER,
  duration_ms INTEGER NOT NULL,
  path TEXT NOT NULL UNIQUE,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  content_hash BLOB NOT NULL,
  format TEXT NOT NULL,
  sample_rate INTEGER NOT NULL,
  channels INTEGER NOT NULL,
  bitrate INTEGER,
  rg_track_gain REAL, rg_track_peak REAL, rg_album_gain REAL, rg_album_peak REAL,
  mbid TEXT,
  isrc TEXT,
  genre TEXT,
  has_lyrics INTEGER NOT NULL DEFAULT 0,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX tracks_album ON tracks(album_id, disc_no, track_no);
CREATE INDEX tracks_hash ON tracks(content_hash);

CREATE TABLE track_artists (
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  artist_id BLOB NOT NULL REFERENCES artists(id),
  position INTEGER NOT NULL,
  PRIMARY KEY (track_id, position)
);
CREATE INDEX track_artists_artist ON track_artists(artist_id);

CREATE TABLE lyrics (
  track_id BLOB PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
  synced INTEGER NOT NULL,
  body TEXT NOT NULL,
  source TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE VIRTUAL TABLE search_fts USING fts5(
  kind UNINDEXED, entity_id UNINDEXED, text,
  tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE playlists (
  id BLOB PRIMARY KEY,
  owner_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE playlist_items (
  id BLOB PRIMARY KEY,
  playlist_id BLOB NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  position TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  UNIQUE (playlist_id, position)
);

CREATE TABLE likes (
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('track', 'album', 'artist')),
  item_id BLOB NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, kind, item_id)
);

CREATE TABLE plays (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  device_id BLOB REFERENCES devices(id) ON DELETE SET NULL,
  started_at INTEGER NOT NULL,
  played_ms INTEGER NOT NULL,
  completed INTEGER NOT NULL
);
CREATE INDEX plays_user_time ON plays(user_id, started_at);

CREATE TABLE playback_sessions (
  user_id BLOB PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  version INTEGER NOT NULL,
  state TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE eternal_analyses (
  content_hash BLOB NOT NULL,
  analysis_key TEXT NOT NULL,
  data BLOB NOT NULL,
  size INTEGER NOT NULL,
  uploaded_by BLOB REFERENCES users(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (content_hash, analysis_key)
);

CREATE TABLE ingest_jobs (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  source TEXT NOT NULL,
  playlist_id BLOB REFERENCES playlists(id) ON DELETE SET NULL,
  status TEXT NOT NULL,
  stage TEXT,
  progress REAL NOT NULL DEFAULT 0,
  title TEXT NOT NULL,
  error TEXT,
  attempts INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX ingest_jobs_user ON ingest_jobs(user_id, created_at);

CREATE TABLE ingest_job_items (
  id BLOB PRIMARY KEY,
  job_id BLOB NOT NULL REFERENCES ingest_jobs(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  title TEXT NOT NULL,
  status TEXT NOT NULL,
  track_id BLOB REFERENCES tracks(id) ON DELETE SET NULL,
  duplicate_of BLOB REFERENCES tracks(id) ON DELETE SET NULL,
  error TEXT
);

CREATE TABLE changes (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  entity TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  op TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
  user_id BLOB,
  at INTEGER NOT NULL
);
CREATE UNIQUE INDEX changes_entity ON changes(entity, entity_id);

CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
