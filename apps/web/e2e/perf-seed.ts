import type { Album, Artist, Change, Track } from "../src/api/types";
import { applyChanges, resetForUser } from "../src/data/persist";

const WORDS = [
  "midnight",
  "morning",
  "evening",
  "cafe",
  "strasse",
  "signal",
  "noise",
  "aurora",
  "winter",
  "summer",
];

function makeLibrary(): Change[] {
  const changes: Change[] = [];
  for (let i = 0; i < 800; i += 1) {
    const name = `${WORDS[i % WORDS.length]} ${WORDS[(i * 7) % WORDS.length]} ${i}`;
    const artist: Artist = { id: `ar${i}`, name, sortName: name, createdAt: i, updatedAt: i };
    changes.push({ seq: i + 1, entity: "artist", op: "upsert", id: artist.id, data: artist });
  }
  for (let i = 0; i < 2000; i += 1) {
    const title = `${WORDS[i % WORDS.length]} ${WORDS[(i * 3) % WORDS.length]} ${i}`;
    const at = 1_700_000_000_000 + i * 1000;
    const album: Album = {
      id: `al${i}`,
      title,
      sortTitle: title,
      artistId: `ar${i % 800}`,
      year: 1990 + (i % 30),
      releaseType: "album",
      createdAt: at,
      updatedAt: at,
    };
    changes.push({ seq: 1000 + i, entity: "album", op: "upsert", id: album.id, data: album });
  }
  for (let i = 0; i < 20000; i += 1) {
    const title = `${WORDS[i % WORDS.length]} ${WORDS[(i * 5) % WORDS.length]} song ${i}`;
    const at = 1_700_000_000_000 + i * 1000;
    const track: Track = {
      id: `t${i}`,
      albumId: `al${i % 2000}`,
      artistIds: [`ar${i % 800}`],
      title,
      sortTitle: title,
      discNo: 1,
      trackNo: (i % 20) + 1,
      durationMs: 180_000,
      format: "flac",
      sampleRate: 44_100,
      channels: 2,
      bitrate: null,
      contentHash: "0".repeat(64),
      artworkId: null,
      hasLyrics: false,
      replayGain: {},
      mbid: null,
      isrc: null,
      genre: null,
      addedAt: at,
      updatedAt: at,
    };
    changes.push({ seq: 5000 + i, entity: "track", op: "upsert", id: track.id, data: track });
  }
  return changes;
}

export async function seedLibrary(userId: string, since: number): Promise<void> {
  await resetForUser(userId);
  const changes = makeLibrary();
  const batchSize = 2500;
  for (let offset = 0; offset < changes.length; offset += batchSize) {
    await applyChanges(changes.slice(offset, offset + batchSize), offset + batchSize);
  }
  await applyChanges([], since);
}
