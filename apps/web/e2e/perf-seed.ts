import type { Album, Artist, Track } from "../src/api/types";
import { resetForUser, saveSnapshot } from "../src/data/persist";
import type { StoreData } from "../src/data/store";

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

function makeLibrary(): StoreData {
  const artists: Artist[] = [];
  const albums: Album[] = [];
  const tracks: Track[] = [];
  for (let i = 0; i < 800; i += 1) {
    const name = `${WORDS[i % WORDS.length]} ${WORDS[(i * 7) % WORDS.length]} ${i}`;
    const artist: Artist = { id: `ar${i}`, name, sortName: name, createdAt: i, updatedAt: i };
    artists.push(artist);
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
    albums.push(album);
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
    tracks.push(track);
  }
  return { artists, albums, tracks, playlists: [], playlistItems: [], likes: [] };
}

export async function seedLibrary(userId: string, since: number): Promise<void> {
  await resetForUser(userId);
  await saveSnapshot(since, makeLibrary());
}
