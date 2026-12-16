import { describe, expect, test } from "vitest";
import type { Album, Track } from "../../api/types";
import type { SearchHit } from "../../data/search";
import { sortTracks } from "../../data/sort";
import {
  filterAlbums,
  groupArtistAlbums,
  sampleAlbums,
  splitSearchHits,
  uniqueIds,
  updateSelection,
} from "./logic";

function album(id: string, title: string, artistId: string, year: number, releaseType: string): Album {
  return {
    id,
    title,
    sortTitle: title,
    artistId,
    year,
    releaseType,
    createdAt: 1,
    updatedAt: 1,
  };
}

function track(
  id: string,
  title: string,
  albumId: string,
  artistIds: string[],
  durationMs: number,
  addedAt: number,
): Track {
  return {
    id,
    albumId,
    artistIds,
    title,
    sortTitle: title,
    discNo: 1,
    trackNo: 1,
    durationMs,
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
    addedAt,
    updatedAt: 1,
  };
}

const artists: Record<string, string> = { ar1: "Beta", ar2: "Alpha" };
const albums: Record<string, string> = { al1: "Zebra", al2: "Apple" };

const tracks = [
  track("t1", "Evening", "al1", ["ar1"], 300_000, 20),
  track("t2", "Morning", "al2", ["ar2"], 100_000, 10),
  track("t3", "Noon", "al2", ["ar1", "ar2"], 200_000, 30),
];

function artistName(id: string): string {
  return artists[id] ?? "";
}

function albumTitle(id: string): string {
  return albums[id] ?? "";
}

describe("track sorting", () => {
  test("sorts by every column in both directions", () => {
    expect(sortTracks(tracks, "title", "asc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t1",
      "t2",
      "t3",
    ]);
    expect(sortTracks(tracks, "title", "desc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t3",
      "t2",
      "t1",
    ]);
    expect(sortTracks(tracks, "artist", "asc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t2",
      "t1",
      "t3",
    ]);
    expect(sortTracks(tracks, "album", "asc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t2",
      "t3",
      "t1",
    ]);
    expect(sortTracks(tracks, "duration", "asc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t2",
      "t3",
      "t1",
    ]);
    expect(sortTracks(tracks, "added", "desc", artistName, albumTitle).map((t) => t.id)).toEqual([
      "t3",
      "t1",
      "t2",
    ]);
  });
});

describe("album helpers", () => {
  const list = [
    album("a1", "Café Noir", "ar1", 2020, "album"),
    album("a2", "Epic", "ar2", 2021, "ep"),
    album("a3", "Lonely", "ar2", 2022, "single"),
    album("a4", "Night", "ar2", 2023, "album"),
  ];

  test("filters on folded title and artist", () => {
    expect(filterAlbums(list, "cafe", artistName).map((item) => item.id)).toEqual(["a1"]);
    expect(filterAlbums(list, "alpha night", artistName).map((item) => item.id)).toEqual(["a4"]);
    expect(filterAlbums(list, "   ", artistName)).toHaveLength(4);
    expect(filterAlbums(list, "beta", artistName).map((item) => item.id)).toEqual(["a1"]);
  });

  test("samples deterministically and uniquely", () => {
    const first = sampleAlbums(list, 2, 7).map((item) => item.id);
    const second = sampleAlbums(list, 2, 7).map((item) => item.id);
    expect(first).toEqual(second);
    expect(first).toHaveLength(2);
    expect(new Set(first).size).toBe(2);
    expect(sampleAlbums(list, 99, 1)).toHaveLength(4);
  });

  test("groups albums and singles and EPs", () => {
    const groups = groupArtistAlbums(list);
    expect(groups.albums.map((item) => item.id)).toEqual(["a1", "a4"]);
    expect(groups.singlesAndEps.map((item) => item.id)).toEqual(["a2", "a3"]);
  });
});

describe("selection", () => {
  const order = ["a", "b", "c", "d"];
  const none = { selected: new Set<string>(), anchor: null as string | null };

  test("selects a single row", () => {
    const next = updateSelection(none, "b", order, {
      shiftKey: false,
      ctrlKey: false,
      metaKey: false,
    });
    expect([...next.selected]).toEqual(["b"]);
    expect(next.anchor).toBe("b");
  });

  test("toggles with ctrl or cmd", () => {
    const first = updateSelection(none, "b", order, {
      shiftKey: false,
      ctrlKey: true,
      metaKey: false,
    });
    const second = updateSelection(first, "d", order, {
      shiftKey: false,
      ctrlKey: false,
      metaKey: true,
    });
    expect([...second.selected].sort()).toEqual(["b", "d"]);
    const third = updateSelection(second, "b", order, {
      shiftKey: false,
      ctrlKey: true,
      metaKey: false,
    });
    expect([...third.selected]).toEqual(["d"]);
    expect(third.anchor).toBe("b");
  });

  test("extends a range with shift", () => {
    const first = updateSelection(none, "b", order, {
      shiftKey: false,
      ctrlKey: false,
      metaKey: false,
    });
    const second = updateSelection(first, "d", order, {
      shiftKey: true,
      ctrlKey: false,
      metaKey: false,
    });
    expect([...second.selected].sort()).toEqual(["b", "c", "d"]);
    expect(second.anchor).toBe("b");
    const backward = updateSelection(second, "a", order, {
      shiftKey: true,
      ctrlKey: false,
      metaKey: false,
    });
    expect(backward.selected.has("a")).toBe(true);
    expect(backward.selected.has("b")).toBe(true);
  });
});

describe("search results", () => {
  test("puts the top hit first and groups the rest by kind", () => {
    const hits: SearchHit[] = [
      { kind: "track", id: "t1", score: 5 },
      { kind: "album", id: "al1", score: 4 },
      { kind: "track", id: "t2", score: 3 },
      { kind: "artist", id: "ar1", score: 2 },
    ];
    const split = splitSearchHits(hits);
    expect(split.top?.id).toBe("t1");
    expect(split.albums.map((hit) => hit.id)).toEqual(["al1"]);
    expect(split.tracks.map((hit) => hit.id)).toEqual(["t2"]);
    expect(split.artists.map((hit) => hit.id)).toEqual(["ar1"]);
    expect(splitSearchHits([]).top).toBeUndefined();
  });

  test("dedupes ids preserving order", () => {
    expect(uniqueIds(["a", "b", "a", "c", "b"])).toEqual(["a", "b", "c"]);
  });
});
