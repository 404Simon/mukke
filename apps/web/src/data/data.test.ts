import { beforeEach, describe, expect, test, vi } from "vitest";
import type {
  Album,
  Artist,
  Change,
  Like,
  Playlist,
  PlaylistItem,
  SyncResponse,
  Track,
} from "../api/types";
import { applyPersistOperations, mergeStoreBatches } from "./persist";
import { SearchIndex, foldText, initSearch, rebuildSearchIndex, search, tokenize } from "./search";
import { LibraryStore, likeKey, store as liveStore } from "./store";
import { SyncController, useSyncStatus, type SyncApi, type SyncPersistence } from "./sync";

function artist(id: string, name: string): Artist {
  return { id, name, sortName: name, createdAt: 1, updatedAt: 1 };
}

function album(id: string, title: string, artistId: string, year = 2024): Album {
  return {
    id,
    title,
    sortTitle: title,
    artistId,
    year,
    releaseType: "album",
    createdAt: 1,
    updatedAt: 1,
  };
}

function track(
  id: string,
  title: string,
  albumId: string,
  artistIds: string[],
  discNo = 1,
  trackNo: number | null = 1,
): Track {
  return {
    id,
    albumId,
    artistIds,
    title,
    sortTitle: title,
    discNo,
    trackNo,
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
    addedAt: 1,
    updatedAt: 1,
  };
}

function playlist(id: string, name: string): Playlist {
  return { id, name, description: "", createdAt: 1, updatedAt: 1 };
}

function playlistItem(
  id: string,
  playlistId: string,
  trackId: string,
  position: string,
  addedAt = 1,
): PlaylistItem {
  return { id, playlistId, trackId, position, addedAt };
}

function like(kind: Like["kind"], itemId: string, createdAt = 1): Like {
  return { kind, itemId, createdAt };
}

function change(entity: Change["entity"], op: Change["op"], id: string, data?: Change["data"]): Change {
  return { seq: 1, entity, op, id, data };
}

function seedStore(): LibraryStore {
  const store = new LibraryStore();
  store.loadAll({
    artists: [artist("ar2", "Zed"), artist("ar1", "Alpha")],
    albums: [
      album("al2", "Second", "ar1", 2025),
      album("al1", "First", "ar1", 2024),
      album("al3", "Other", "ar2", 2020),
    ],
    tracks: [
      track("t3", "Evening", "al1", ["ar1"], 1, 3),
      track("t1", "Morning", "al1", ["ar1"], 1, 1),
      track("t2", "Noon", "al1", ["ar1", "ar2"], 1, 2),
      track("t4", "Night", "al2", ["ar1"], 2, 1),
      track("t5", "Dawn", "al2", ["ar1"], 1, 1),
    ],
    playlists: [playlist("p1", "Road trip"), playlist("p2", "Focus")],
    playlistItems: [
      playlistItem("pi3", "p1", "t3", "c"),
      playlistItem("pi1", "p1", "t1", "a"),
      playlistItem("pi2", "p1", "t2", "b"),
      playlistItem("pi4", "p2", "t4", "a"),
    ],
    likes: [like("track", "t1", 10), like("track", "t2", 20), like("album", "al1", 5)],
  });
  return store;
}

describe("library store", () => {
  test("maintains indexes in disc, track, position and name order", () => {
    const store = seedStore();
    expect(store.getAlbumTracks("al1").map((item) => item.id)).toEqual(["t1", "t2", "t3"]);
    expect(store.getAlbumTracks("al2").map((item) => item.id)).toEqual(["t5", "t4"]);
    expect(store.getArtistAlbums("ar1").map((item) => item.id)).toEqual(["al1", "al2"]);
    expect(store.getArtistAlbums("ar2").map((item) => item.id)).toEqual(["al3"]);
    expect(store.getArtistTracks("ar2").map((item) => item.id)).toEqual(["t2"]);
    expect(store.getPlaylistItems("p1").map((item) => item.id)).toEqual(["pi1", "pi2", "pi3"]);
    expect(store.getPlaylists().map((item) => item.id)).toEqual(["p2", "p1"]);
    expect(store.getAlbums("title").map((item) => item.id)).toEqual(["al1", "al3", "al2"]);
    expect(store.getAlbums("year").map((item) => item.id)).toEqual(["al2", "al1", "al3"]);
    expect(store.getArtists("name").map((item) => item.id)).toEqual(["ar1", "ar2"]);
    expect(store.getArtists("tracks").map((item) => item.id)).toEqual(["ar1", "ar2"]);
    expect(store.likedIds("track")).toEqual(["t2", "t1"]);
    expect(store.isLiked("album", "al1")).toBe(true);
    expect(store.isLiked("album", "al2")).toBe(false);
    expect(store.counts()).toEqual({ artists: 2, albums: 3, tracks: 5, playlists: 2 });
  });

  test("updates indexes when entities change or are deleted", () => {
    const store = seedStore();
    store.applyChanges([
      change("track", "upsert", "t1", { ...track("t1", "Morning", "al2", ["ar2"], 1, 1) }),
    ]);
    expect(store.getAlbumTracks("al1").map((item) => item.id)).toEqual(["t2", "t3"]);
    expect(store.getAlbumTracks("al2").map((item) => item.id)).toEqual(["t5", "t1", "t4"]);
    expect(store.getArtistTracks("ar2").map((item) => item.id)).toEqual(["t1", "t2"]);
    store.applyChanges([change("playlistItem", "upsert", "pi1", playlistItem("pi1", "p1", "t1", "z"))]);
    expect(store.getPlaylistItems("p1").map((item) => item.id)).toEqual(["pi2", "pi3", "pi1"]);
    store.applyChanges([change("playlist", "delete", "p1")]);
    expect(store.getPlaylist("p1")).toBeUndefined();
    expect(store.getPlaylistItems("p1")).toEqual([]);
    store.applyChanges([change("like", "upsert", likeKey("artist", "ar1"), like("artist", "ar1", 30))]);
    expect(store.isLiked("artist", "ar1")).toBe(true);
    store.applyChanges([change("like", "delete", likeKey("track", "t1"))]);
    expect(store.isLiked("track", "t1")).toBe(false);
  });

  test("artist change touches only its albums and tracks, playlist delete only its items", () => {
    const store = seedStore();
    const seen: unknown[] = [];
    const off = store.subscribeEntities((affected) => seen.push(affected));
    store.applyChanges([change("artist", "upsert", "ar2", artist("ar2", "Renamed"))]);
    const upsert = seen[0] as { albums: Set<string>; tracks: Set<string> };
    expect([...upsert.albums]).toEqual(["al3"]);
    expect([...upsert.tracks]).toEqual(["t2"]);
    store.applyChanges([change("playlist", "delete", "p1")]);
    const del = seen[1] as { playlistItems: Set<string> };
    expect([...del.playlistItems].sort()).toEqual(["pi1", "pi2", "pi3"]);
    expect(store.getPlaylistItems("p2").map((item) => item.id)).toEqual(["pi4"]);
    off();
  });

  test("subscribeKinds fires only for its kinds and versions bump per kind", () => {
    const store = seedStore();
    let likesCalls = 0;
    const off = store.subscribeKinds(["likes"], () => {
      likesCalls += 1;
    });
    const tracksVersion = store.entityVersion("tracks");
    const likesVersion = store.entityVersion("likes");
    store.applyChanges([change("track", "upsert", "t1", track("t1", "Changed", "al1", ["ar1"]))]);
    expect(likesCalls).toBe(0);
    expect(store.entityVersion("tracks")).toBe(tracksVersion + 1);
    expect(store.entityVersion("likes")).toBe(likesVersion);
    store.applyChanges([change("like", "upsert", likeKey("track", "t3"), like("track", "t3", 40))]);
    expect(likesCalls).toBe(1);
    expect(store.entityVersion("likes")).toBe(likesVersion + 1);
    off();
    store.applyChanges([change("like", "delete", likeKey("track", "t3"))]);
    expect(likesCalls).toBe(1);
  });

  test("sorted tracks, counts, playlists and summaries keep stable references until inputs change", () => {
    const store = seedStore();
    const sorted = store.getSortedTracks("title", "asc");
    expect(sorted.map((item) => item.id)).toEqual(["t5", "t3", "t1", "t4", "t2"]);
    const counts = store.artistCounts("ar1");
    expect(counts).toEqual({ tracks: 5, albums: 2 });
    expect(store.artistCounts("ar2")).toEqual({ tracks: 1, albums: 1 });
    const playlists = store.getPlaylists();
    const items = store.getPlaylistItems("p1");
    const summary = store.playlistSummary("p1");
    expect(summary).toEqual({ count: 3, durationMs: 540_000, artworkId: null });

    store.applyChanges([change("like", "upsert", likeKey("track", "t4"), like("track", "t4", 50))]);
    expect(store.getSortedTracks("title", "asc")).toBe(sorted);
    expect(store.artistCounts("ar1")).toBe(counts);
    expect(store.getPlaylists()).toBe(playlists);
    expect(store.getPlaylistItems("p1")).toBe(items);
    expect(store.playlistSummary("p1")).toBe(summary);

    store.applyChanges([change("track", "upsert", "t1", { ...track("t1", "Morning", "al1", ["ar1"]), durationMs: 1000 })]);
    expect(store.getSortedTracks("title", "asc")).not.toBe(sorted);
    const nextSummary = store.playlistSummary("p1");
    expect(nextSummary).not.toBe(summary);
    expect(nextSummary.durationMs).toBe(1000 + 360_000);

    store.applyChanges([change("track", "upsert", "t5", { ...track("t5", "Dawn", "al2", ["ar1"]), durationMs: 999 })]);
    expect(store.playlistSummary("p1")).toBe(nextSummary);
  });

  test("playlist summary takes the first track artwork and updates on item changes", () => {
    const store = seedStore();
    store.applyChanges([
      change("track", "upsert", "t1", { ...track("t1", "Morning", "al1", ["ar1"]), artworkId: "art-1" }),
    ]);
    expect(store.playlistSummary("p1").artworkId).toBe("art-1");
    const before = store.playlistSummary("p1");
    store.applyChanges([change("playlistItem", "upsert", "pi9", playlistItem("pi9", "p1", "t2", "0"))]);
    const after = store.playlistSummary("p1");
    expect(after).not.toBe(before);
    expect(after.count).toBe(4);
  });

  test("optimistic patch rolls back only until a sync change replaces it", () => {
    const store = seedStore();
    const rollbackRename = store.applyOptimistic({
      changes: [{ entity: "playlist", op: "upsert", id: "p1", data: playlist("p1", "Renamed") }],
    });
    expect(store.getPlaylist("p1")?.name).toBe("Renamed");
    rollbackRename();
    expect(store.getPlaylist("p1")?.name).toBe("Road trip");

    const rollbackCreate = store.applyOptimistic({
      changes: [
        { entity: "playlist", op: "upsert", id: "p3", data: playlist("p3", "New") },
        { entity: "playlistItem", op: "upsert", id: "pi9", data: playlistItem("pi9", "p3", "t1", "a") },
      ],
    });
    expect(store.getPlaylist("p3")?.name).toBe("New");
    expect(store.getPlaylistItems("p3").map((item) => item.id)).toEqual(["pi9"]);
    rollbackCreate();
    expect(store.getPlaylist("p3")).toBeUndefined();
    expect(store.getPlaylistItems("p3")).toEqual([]);

    const rollbackReplaced = store.applyOptimistic({
      changes: [{ entity: "playlist", op: "upsert", id: "p1", data: playlist("p1", "Optimistic") }],
    });
    store.applyChanges([change("playlist", "upsert", "p1", playlist("p1", "From server"))]);
    rollbackReplaced();
    expect(store.getPlaylist("p1")?.name).toBe("From server");

    const rollbackDelete = store.applyOptimistic({
      changes: [{ entity: "playlist", op: "delete", id: "p2" }],
    });
    expect(store.getPlaylist("p2")).toBeUndefined();
    rollbackDelete();
    expect(store.getPlaylist("p2")?.name).toBe("Focus");
  });
});

describe("persistence batching", () => {
  test("bulkPut and bulkDelete are called once per table per batch, chunked at 500", async () => {
    const orphans: string[] = [];
    function fakeTable<T>() {
      const puts: T[][] = [];
      const dels: string[][] = [];
      return {
        puts,
        dels,
        bulkPut: async (items: readonly T[]) => {
          puts.push([...items]);
        },
        bulkDelete: async (ids: readonly string[]) => {
          dels.push([...ids]);
        },
        where: (_index: string) => ({
          equals: (id: string) => ({
            delete: async () => {
              orphans.push(id);
            },
          }),
        }),
      };
    }
    const tables = {
      artists: fakeTable<Artist>(),
      albums: fakeTable<Album>(),
      tracks: fakeTable<Track>(),
      playlists: fakeTable<Playlist>(),
      playlistItems: fakeTable<PlaylistItem>(),
      likes: fakeTable<unknown>(),
    };
    const db = tables as unknown as Parameters<typeof applyPersistOperations>[0];
    await applyPersistOperations(db, [
      { entity: "artist", op: "upsert", id: "ar1", data: artist("ar1", "Alpha") },
      { entity: "artist", op: "upsert", id: "ar2", data: artist("ar2", "Zed") },
      { entity: "track", op: "upsert", id: "t1", data: track("t1", "Morning", "al1", ["ar1"]) },
      { entity: "like", op: "upsert", id: "track:t1", data: like("track", "t1", 3) },
      { entity: "track", op: "delete", id: "t2" },
      { entity: "playlist", op: "delete", id: "p1" },
    ]);
    expect(tables.artists.puts).toHaveLength(1);
    expect(tables.artists.puts[0]).toHaveLength(2);
    expect(tables.tracks.puts).toHaveLength(1);
    expect(tables.tracks.dels).toEqual([["t2"]]);
    expect(tables.albums.puts).toEqual([]);
    expect(tables.likes.puts[0]).toEqual([{ kind: "track", itemId: "t1", createdAt: 3, key: "track:t1" }]);
    expect(orphans).toEqual(["p1"]);

    const many: Track[] = [];
    for (let i = 0; i < 501; i += 1) many.push(track(`t${i}`, `Song ${i}`, "al1", ["ar1"]));
    await applyPersistOperations(db, many.map((item) => ({ entity: "track" as const, op: "upsert" as const, id: item.id, data: item })));
    expect(tables.tracks.puts.slice(1).map((chunk) => chunk.length)).toEqual([500, 1]);
  });
});

describe("hydration", () => {
  test("one emit per hydration when chunks are merged before loading", () => {
    const store = new LibraryStore();
    let emits = 0;
    store.subscribe(() => {
      emits += 1;
    });
    const merged = mergeStoreBatches([
      { artists: [artist("ar1", "Alpha")], tracks: [track("t1", "Morning", "al1", ["ar1"])] },
      { albums: [album("al1", "First", "ar1")], tracks: [track("t2", "Noon", "al1", ["ar1"])] },
    ]);
    expect(merged.tracks?.map((item) => item.id)).toEqual(["t1", "t2"]);
    store.loadChunk(merged);
    expect(emits).toBe(1);
    expect(store.getAlbumTracks("al1").map((item) => item.id)).toEqual(["t1", "t2"]);
  });
});

describe("search", () => {
  test("folds case, diacritics and eszett", () => {
    expect(foldText("Café Straße")).toBe("cafe strasse");
    expect(foldText("Über ÄÖÜ")).toBe("uber aou");
    expect(tokenize("Signal-to-Noise")).toEqual(["signal", "to", "noise"]);
  });

  test("ranks exact over prefix, titles over artists and liked slightly higher", () => {
    const index = new SearchIndex();
    index.put("artist", "a1", new Map([["night", 1]]));
    index.put("album", "al1", new Map([["nightfall", 1]]));
    index.put("track", "t1", new Map([["nightfall", 1], ["night", 0.65]]));
    index.put("track", "t2", new Map([["night", 0.65]]));
    const hits = index.query("night", 10, (kind, id) => kind === "track" && id === "t2");
    expect(hits[0]?.id).toBe("a1");
    expect(hits.find((hit) => hit.id === "t1")?.score).toBeGreaterThan(
      hits.find((hit) => hit.id === "al1")?.score ?? 0,
    );
    expect(hits.find((hit) => hit.id === "t2")?.score).toBeGreaterThan(0.65);
    expect(index.query("nightfa").map((hit) => hit.id)).toContain("al1");
    expect(index.query("nomatch")).toEqual([]);
  });

  test("inserts and removes tokens in the sorted list without re-preparing", () => {
    const idx = new SearchIndex();
    idx.put("track", "t1", new Map([["apple", 1]]));
    idx.prepare();
    idx.put("track", "t2", new Map([["apricot", 1]]));
    expect(idx.query("apr").map((hit) => hit.id)).toEqual(["t2"]);
    idx.removeKey("track", "t1");
    expect(idx.query("app")).toEqual([]);
    idx.put("track", "t1", new Map([["apple", 1]]));
    expect(idx.query("app").map((hit) => hit.id)).toEqual(["t1"]);
    idx.put("track", "t1", new Map([["apply", 1]]));
    expect(idx.query("apple")).toEqual([]);
    expect(idx.query("apply").map((hit) => hit.id)).toEqual(["t1"]);
  });

  test("updates from store changes without a full rebuild", () => {
    liveStore.clear();
    initSearch();
    liveStore.loadAll({
      artists: [artist("ar1", "The Testers")],
      albums: [album("al1", "First Light", "ar1")],
      tracks: [track("t1", "Morning", "al1", ["ar1"])],
      playlists: [],
      playlistItems: [],
      likes: [],
    });
    expect(search("morning").map((hit) => hit.id)).toEqual(["t1"]);
    liveStore.applyChanges([change("track", "upsert", "t1", track("t1", "Evening", "al1", ["ar1"]))]);
    expect(search("morning")).toEqual([]);
    expect(search("evening").map((hit) => hit.id)).toEqual(["t1"]);
    liveStore.clear();
  });

  test.skipIf(!import.meta.env.MUKKE_BUDGETS)("budget: answers a keystroke over 20,000 tracks in under 8 ms", () => {
    const store = liveStore;
    store.clear();
    const artists: Artist[] = [];
    const albums: Album[] = [];
    const tracks: Track[] = [];
    const words = ["midnight", "morning", "evening", "cafe", "strasse", "signal", "noise", "aurora", "winter", "summer"];
    for (let i = 0; i < 800; i += 1) {
      artists.push(artist(`ar${i}`, `${words[i % words.length]} ${words[(i * 7) % words.length]} ${i}`));
    }
    for (let i = 0; i < 2000; i += 1) {
      albums.push(album(`al${i}`, `${words[i % words.length]} ${words[(i * 3) % words.length]} ${i}`, `ar${i % 800}`));
    }
    for (let i = 0; i < 20000; i += 1) {
      tracks.push(
        track(
          `t${i}`,
          `${words[i % words.length]} ${words[(i * 5) % words.length]} song ${i}`,
          `al${i % 2000}`,
          [`ar${i % 800}`],
          1,
          i,
        ),
      );
    }
    store.loadAll({ artists, albums, tracks, playlists: [], playlistItems: [], likes: [] });
    const started = performance.now();
    rebuildSearchIndex();
    const buildMs = performance.now() - started;
    expect(buildMs).toBeLessThan(5000);
    const queries: string[] = [];
    for (const word of ["midnight", "aurora", "summer", "signal"]) {
      for (let length = 1; length <= word.length; length += 1) queries.push(word.slice(0, length));
    }
    for (const query of queries) search(query, 20);
    let worst = 0;
    let total = 0;
    let worstQuery = "";
    for (const query of queries) {
      const start = performance.now();
      const hits = search(query, 20);
      const elapsed = performance.now() - start;
      if (elapsed > worst) {
        worst = elapsed;
        worstQuery = query;
      }
      total += elapsed;
      expect(hits.length).toBeGreaterThan(0);
    }
    const average = total / queries.length;
    console.info(
      `search 20k: build ${buildMs.toFixed(0)} ms, average ${average.toFixed(2)} ms, worst ${worst.toFixed(2)} ms (${worstQuery})`,
    );
    expect(average).toBeLessThan(8);
    expect(worst).toBeLessThan(30);
    store.clear();
  });
});

describe("sync controller", () => {
  beforeEach(() => {
    useSyncStatus.setState({ syncing: false, firstSync: false, progress: null, error: null });
  });

  function memoryPersistence() {
    const calls: { changes: Change[]; nextSince: number }[] = [];
    let clears = 0;
    const persistence: SyncPersistence = {
      clear: async () => {
        clears += 1;
      },
      applyChanges: async (changes, nextSince) => {
        calls.push({ changes, nextSince });
      },
    };
    return { persistence, calls, clears: () => clears };
  }

  function pagedApi(pages: Map<number, SyncResponse>): SyncApi {
    const requested: number[] = [];
    return {
      page: async (since) => {
        requested.push(since);
        const page = pages.get(since);
        if (page === undefined) throw new Error(`unexpected since ${since}`);
        return page;
      },
    };
  }

  test("pages until hasMore is false and persists every batch with its since", async () => {
    const store = new LibraryStore();
    const { persistence, calls } = memoryPersistence();
    const pages = new Map<number, SyncResponse>([
      [
        0,
        {
          reset: false,
          changes: [change("artist", "upsert", "ar1", artist("ar1", "Alpha"))],
          nextSince: 1,
          hasMore: true,
          serverSeq: 4,
        },
      ],
      [
        1,
        {
          reset: false,
          changes: [
            change("album", "upsert", "al1", album("al1", "First", "ar1")),
            change("track", "upsert", "t1", track("t1", "Morning", "al1", ["ar1"])),
          ],
          nextSince: 3,
          hasMore: true,
          serverSeq: 4,
        },
      ],
      [
        3,
        {
          reset: false,
          changes: [change("track", "upsert", "t2", track("t2", "Noon", "al1", ["ar1"], 1, 2))],
          nextSince: 4,
          hasMore: false,
          serverSeq: 4,
        },
      ],
    ]);
    const controller = new SyncController({ api: pagedApi(pages), persist: persistence, store });
    controller.begin(0, true);
    await controller.now();
    expect(controller.since).toBe(4);
    expect(store.getAlbumTracks("al1").map((item) => item.id)).toEqual(["t1", "t2"]);
    expect(calls.map((call) => call.nextSince)).toEqual([1, 3, 4]);
    expect(calls.map((call) => call.changes.length)).toEqual([1, 2, 1]);
    expect(useSyncStatus.getState().syncing).toBe(false);
    expect(useSyncStatus.getState().error).toBeNull();
  });

  test("handles reset by clearing local data and paging again from zero", async () => {
    const store = new LibraryStore();
    store.loadAll({
      artists: [artist("old", "Old")],
      albums: [],
      tracks: [],
      playlists: [],
      playlistItems: [],
      likes: [],
    });
    const { persistence, clears } = memoryPersistence();
    const pages = new Map<number, SyncResponse>([
      [
        9,
        { reset: true, changes: [], nextSince: 9, hasMore: false, serverSeq: 2 },
      ],
      [
        0,
        {
          reset: false,
          changes: [change("artist", "upsert", "new", artist("new", "New"))],
          nextSince: 1,
          hasMore: false,
          serverSeq: 2,
        },
      ],
    ]);
    const controller = new SyncController({ api: pagedApi(pages), persist: persistence, store });
    controller.begin(9, false);
    await controller.now();
    expect(clears()).toBe(1);
    expect(controller.since).toBe(1);
    expect(store.getArtist("old")).toBeUndefined();
    expect(store.getArtist("new")?.name).toBe("New");
  });

  test("debounces changed frames by 300 ms", async () => {
    vi.useFakeTimers();
    const store = new LibraryStore();
    const { persistence } = memoryPersistence();
    const requested: number[] = [];
    const api: SyncApi = {
      page: async (since) => {
        requested.push(since);
        return { reset: false, changes: [], nextSince: since, hasMore: false, serverSeq: 0 };
      },
    };
    const controller = new SyncController({ api, persist: persistence, store });
    controller.begin(0, false);
    controller.schedule();
    controller.schedule();
    await vi.advanceTimersByTimeAsync(299);
    expect(requested).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(requested).toEqual([0]);
    vi.useRealTimers();
  });
});
