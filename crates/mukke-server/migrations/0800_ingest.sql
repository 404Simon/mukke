ALTER TABLE ingest_jobs ADD COLUMN force INTEGER NOT NULL DEFAULT 0;
CREATE INDEX ingest_jobs_status ON ingest_jobs(status, created_at);
