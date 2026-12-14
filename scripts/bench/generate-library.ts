import { randomBytes } from "node:crypto";
import {
  copyFileSync,
  linkSync,
  mkdirSync,
  openSync,
  closeSync,
  rmSync,
  statSync,
  utimesSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const out = resolve(process.argv[2] ?? join(root, "dev-data/bench"));
const dataDir = join(out, "data");
const libraryDir = join(out, "library-music");
const scanMusicDir = join(out, "music");
const dbPath = join(dataDir, "mukke.db");
const migrations = join(root, "crates/mukke-server/migrations");
const fixtures = join(root, "crates/mukke-server/fixtures");
const fixture = join(fixtures, "The Testers/First Light (2024)/03 - Evening.opus");

const TRACKS = 20_000;
const ALBUMS = 2_000;
const ARTISTS = 800;
const SCAN_FILES = 2_000;
const TRACKS_PER_ALBUM = TRACKS / ALBUMS;

function uuid(prefix: number, index: number): { blob: Buffer; text: string } {
  const bytes = randomBytes(16);
  bytes.writeUInt32BE(prefix >>> 0, 0);
  bytes.writeUInt32BE(index >>> 0, 4);
  bytes[6] = (bytes[6]! & 0x0f) | 0x70;
  bytes[8] = (bytes[8]! & 0x3f) | 0x80;
  const hex = bytes.toString("hex");
  const text = `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
  return { blob: bytes, text };
}

function migrate(): void {
  rmSync(dataDir, { recursive: true, force: true });
  mkdirSync(dataDir, { recursive: true });
  closeSync(openSync(dbPath, "a"));
  const result = spawnSync("sqlx", ["migrate", "run", "--source", migrations], {
    cwd: root,
    env: { ...process.env, DATABASE_URL: `sqlite:${dbPath}` },
    stdio: "inherit",
  });
  if (result.error !== undefined) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

function linkOrCopy(source: string, target: string): void {
  mkdirSync(dirname(target), { recursive: true });
  rmSync(target, { force: true });
  try {
    linkSync(source, target);
  } catch {
    copyFileSync(source, target);
    const stat = statSync(source);
    utimesSync(target, stat.atime, stat.mtime);
  }
}

function buildMusic(): { size: number; mtime: number } {
  rmSync(libraryDir, { recursive: true, force: true });
  rmSync(scanMusicDir, { recursive: true, force: true });
  const stat = statSync(fixture);
  const source = { size: stat.size, mtime: Math.floor(stat.mtimeMs) };
  for (let index = 0; index < TRACKS; index += 1) {
    const album = Math.floor(index / TRACKS_PER_ALBUM);
    const artist = album % ARTISTS;
    const trackNo = (index % TRACKS_PER_ALBUM) + 1;
    const relative = `Artist ${String(artist).padStart(4, "0")}/Album ${String(album).padStart(4, "0")}/${String(trackNo).padStart(2, "0")} - Track ${index}.opus`;
    linkOrCopy(fixture, join(libraryDir, relative));
  }
  for (let index = 0; index < SCAN_FILES; index += 1) {
    const relative = `scan-${String(Math.floor(index / 50)).padStart(3, "0")}/track-${String(index).padStart(4, "0")}.opus`;
    const target = join(scanMusicDir, relative);
    mkdirSync(dirname(target), { recursive: true });
    copyFileSync(fixture, target);
  }
  return source;
}

function populate(source: { size: number; mtime: number }): void {
  const db = new DatabaseSync(dbPath);
  db.exec("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;");
  const now = Date.now();
  const artists = Array.from({ length: ARTISTS }, (_, index) => {
    const id = uuid(1, index);
    return {
      id,
      name: index % 10 === 0 ? `The Artist ${index}` : `Artist ${index}`,
      sortName: `Artist ${String(index).padStart(4, "0")}`,
      matchKey: `artist-${index}`,
    };
  });
  const albums = Array.from({ length: ALBUMS }, (_, index) => {
    const id = uuid(2, index);
    const artist = artists[index % ARTISTS]!;
    return {
      id,
      title: index % 7 === 0 ? `Midnight Album ${index}` : `Album ${index}`,
      sortTitle: `Album ${String(index).padStart(4, "0")}`,
      artistId: artist.id,
      artistName: artist.name,
      year: 2000 + (index % 25),
      matchKey: `album-${index}`,
    };
  });

  db.exec("BEGIN");
  const insertArtist = db.prepare(
    `INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
     VALUES (?, ?, ?, ?, ?, ?)`,
  );
  const insertAlbum = db.prepare(
    `INSERT INTO albums (id, title, sort_title, artist_id, year, release_type, match_key, created_at, updated_at)
     VALUES (?, ?, ?, ?, ?, 'album', ?, ?, ?)`,
  );
  const insertTrack = db.prepare(
    `INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms, path, size, mtime,
                         content_hash, format, sample_rate, channels, bitrate, added_at, updated_at)
     VALUES (?, ?, ?, ?, 1, ?, 180000, ?, ?, ?, ?, 'opus', 48000, 2, 128000, ?, ?)`,
  );
  const insertTrackArtist = db.prepare(
    "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, 0)",
  );
  const insertFts = db.prepare(
    "INSERT INTO search_fts (kind, entity_id, text) VALUES (?, ?, ?)",
  );
  const insertChange = db.prepare(
    "INSERT INTO changes (entity, entity_id, op, at) VALUES (?, ?, 'upsert', ?)",
  );

  for (const artist of artists) {
    insertArtist.run(artist.id.blob, artist.name, artist.sortName, artist.matchKey, now, now);
    insertFts.run("artist", artist.id.blob, artist.name);
    insertChange.run("artist", artist.id.text, now);
  }
  for (const album of albums) {
    insertAlbum.run(
      album.id.blob,
      album.title,
      album.sortTitle,
      album.artistId.blob,
      album.year,
      album.matchKey,
      now,
      now,
    );
    insertFts.run("album", album.id.blob, `${album.title} ${album.artistName}`);
    insertChange.run("album", album.id.text, now);
  }
  for (let index = 0; index < TRACKS; index += 1) {
    const albumIndex = Math.floor(index / TRACKS_PER_ALBUM);
    const artistIndex = albumIndex % ARTISTS;
    const album = albums[albumIndex]!;
    const artist = artists[artistIndex]!;
    const trackNo = (index % TRACKS_PER_ALBUM) + 1;
    const id = uuid(3, index);
    const title =
      index % 11 === 0
        ? `Midnight song ${index}`
        : index % 13 === 0
          ? `Straße ${index}`
          : `Track ${index}`;
    const relative = `Artist ${String(artistIndex).padStart(4, "0")}/Album ${String(albumIndex).padStart(4, "0")}/${String(trackNo).padStart(2, "0")} - Track ${index}.opus`;
    const contentHash = randomBytes(32);
    insertTrack.run(
      id.blob,
      album.id.blob,
      title,
      title,
      trackNo,
      relative,
      source.size,
      source.mtime,
      contentHash,
      now,
      now,
    );
    insertTrackArtist.run(id.blob, artist.id.blob);
    insertFts.run("track", id.blob, `${title} ${artist.name} ${album.title}`);
    insertChange.run("track", id.text, now);
  }
  db.exec("COMMIT");
  db.close();
  console.log(
    `generated ${TRACKS} tracks, ${ALBUMS} albums, ${ARTISTS} artists at ${dbPath}; ` +
      `${TRACKS} library files in ${libraryDir}; ${SCAN_FILES} scan files in ${scanMusicDir}`,
  );
}

function verify(): void {
  const db = new DatabaseSync(dbPath, { readOnly: true });
  const count = (table: string): number =>
    Number((db.prepare(`SELECT COUNT(*) AS n FROM ${table}`).get() as { n: number }).n);
  const tracks = count("tracks");
  const albums = count("albums");
  const artists = count("artists");
  db.close();
  if (tracks !== TRACKS || albums !== ALBUMS || artists !== ARTISTS) {
    throw new Error(`library counts ${tracks}/${albums}/${artists} do not match ${TRACKS}/${ALBUMS}/${ARTISTS}`);
  }
}

migrate();
const source = buildMusic();
populate(source);
verify();
