import { beforeEach, describe, expect, test, vi } from "vitest";
import type { Album, Artist, Like, Playlist, PlaylistItem, Track } from "../../api/types";
import { store } from "../../data/store";
import { groupHistory } from "./history-utils";
import {
  addPlaylistItems,
  addTracksToPlaylist,
  createPlaylist,
  deletePlaylist,
  movePlaylistItems,
  removePlaylistItems,
  setLike,
  updatePlaylist,
} from "./mutations";
import { fractionalBetween, positionsAfter } from "./positions";

const mocks = vi.hoisted(() => ({
  post: vi.fn(),
  patch: vi.fn(),
  delete: vi.fn(),
  put: vi.fn(),
  toast: vi.fn(),
}));

vi.mock("../../api/client", () => ({
  api: {
    POST: (...args: unknown[]) => mocks.post(...args),
    PATCH: (...args: unknown[]) => mocks.patch(...args),
    DELETE: (...args: unknown[]) => mocks.delete(...args),
    PUT: (...args: unknown[]) => mocks.put(...args),
  },
  unwrap: async (result: unknown) => {
    const resolved = (await result) as { data?: unknown; error?: unknown };
    if (resolved.error !== undefined) throw resolved.error;
    return resolved.data;
  },
}));

vi.mock("../../ui/toast", () => ({ toast: mocks.toast }));

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function artist(id: string, name: string): Artist {
  return { id, name, sortName: name, createdAt: 1, updatedAt: 1 };
}

function album(id: string, title: string, artistId: string): Album {
  return {
    id,
    title,
    sortTitle: title,
    artistId,
    year: 2024,
    releaseType: "album",
    createdAt: 1,
    updatedAt: 1,
  };
}

function track(id: string, title: string): Track {
  return {
    id,
    albumId: "al1",
    artistIds: ["ar1"],
    title,
    sortTitle: title,
    discNo: 1,
    trackNo: 1,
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

function playlist(id: string, name: string, description = ""): Playlist {
  return { id, name, description, createdAt: 1, updatedAt: 1 };
}

function item(id: string, playlistId: string, trackId: string, position: string): PlaylistItem {
  return { id, playlistId, trackId, position, addedAt: 1 };
}

function seedStore() {
  store.loadAll({
    artists: [artist("ar1", "The Testers")],
    albums: [album("al1", "First Light", "ar1")],
    tracks: [track("t1", "Morning"), track("t2", "Noon"), track("t3", "Evening")],
    playlists: [playlist("p1", "Road trip")],
    playlistItems: [
      item("pi1", "p1", "t1", "00000001"),
      item("pi2", "p1", "t2", "00000002"),
      item("pi3", "p1", "t3", "00000003"),
    ],
    likes: [],
  });
}

beforeEach(() => {
  vi.clearAllMocks();
  store.clear();
  seedStore();
});

describe("fractional positions", () => {
  test("orders start, end and between keys", () => {
    const first = fractionalBetween(null, null);
    expect(first).toBe("V0000000");
    const start = fractionalBetween(null, first);
    const end = fractionalBetween(first, null);
    const middle = fractionalBetween(start, end);
    expect(start < first).toBe(true);
    expect(first < end).toBe(true);
    expect(start < middle && middle < end).toBe(true);
    const next = fractionalBetween(end, null);
    expect(end < next).toBe(true);
  });

  test("appends a run of keys in ascending order", () => {
    const existing = [
      item("a", "p1", "t1", fractionalBetween(null, null)),
      item("b", "p1", "t2", fractionalBetween(fractionalBetween(null, null), null)),
    ];
    const keys = positionsAfter(existing, undefined, 300);
    expect(keys.length).toBe(300);
    expect(keys[0]! > existing[1]!.position).toBe(true);
    for (let i = 1; i < keys.length; i += 1) {
      expect(keys[i]! > keys[i - 1]!).toBe(true);
    }
  });
});

describe("playlist mutations", () => {
  test("creates a playlist optimistically with a client UUIDv7 and applies the response", async () => {
    const pending = deferred<{ data: Playlist }>();
    mocks.post.mockReturnValue(pending.promise);
    const promise = createPlaylist("Fresh", "A description");
    const optimistic = store.getPlaylists().find((entry) => entry.name === "Fresh");
    expect(optimistic).toBeDefined();
    expect(optimistic?.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(mocks.post).toHaveBeenCalledWith("/api/v1/playlists", {
      body: { id: optimistic?.id, name: "Fresh", description: "A description" },
    });
    const saved: Playlist = { ...optimistic!, updatedAt: 99 };
    pending.resolve({ data: saved });
    const result = await promise;
    expect(result?.id).toBe(optimistic?.id);
    expect(store.getPlaylist(optimistic!.id)?.updatedAt).toBe(99);
  });

  test("rolls back a failed create and shows a toast", async () => {
    mocks.post.mockRejectedValue(new Error("offline"));
    const result = await createPlaylist("Broken");
    expect(result).toBeNull();
    expect(store.getPlaylists().find((entry) => entry.name === "Broken")).toBeUndefined();
    expect(mocks.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Couldn't create playlist", description: "offline" }),
    );
  });

  test("renames optimistically and rolls back on error", async () => {
    const pending = deferred<{ data: Playlist }>();
    mocks.patch.mockReturnValue(pending.promise);
    const promise = updatePlaylist("p1", { name: "Renamed" });
    expect(store.getPlaylist("p1")?.name).toBe("Renamed");
    const saved = { ...store.getPlaylist("p1")!, name: "Renamed", updatedAt: 50 };
    pending.resolve({ data: saved });
    expect(await promise).toBe(true);
    expect(store.getPlaylist("p1")?.updatedAt).toBe(50);

    mocks.patch.mockRejectedValue(new Error("denied"));
    expect(await updatePlaylist("p1", { name: "Nope" })).toBe(false);
    expect(store.getPlaylist("p1")?.name).toBe("Renamed");
    expect(mocks.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Couldn't save playlist" }),
    );
  });

  test("deletes optimistically and restores items on failure", async () => {
    const pending = deferred<{ data: undefined }>();
    mocks.delete.mockReturnValue(pending.promise);
    const promise = deletePlaylist("p1");
    expect(store.getPlaylist("p1")).toBeUndefined();
    expect(store.getPlaylistItems("p1")).toEqual([]);
    pending.reject(new Error("busy"));
    expect(await promise).toBe(false);
    expect(store.getPlaylist("p1")?.name).toBe("Road trip");
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi1", "pi2", "pi3"]);
    expect(mocks.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Couldn't delete playlist" }),
    );
  });

  test("adds 300 tracks to the store before the request resolves", async () => {
    const pending = deferred<{ data: PlaylistItem[] }>();
    mocks.post.mockReturnValue(pending.promise);
    const trackIds = Array.from({ length: 300 }, (_, index) => `t${(index % 3) + 1}`);
    const started = performance.now();
    const promise = addPlaylistItems("p1", trackIds);
    const elapsed = performance.now() - started;
    const items = store.getPlaylistItems("p1");
    expect(items.length).toBe(303);
    expect(elapsed).toBeLessThan(100);
    expect(new Set(items.slice(3).map((entry) => entry.id)).size).toBe(300);
    const positions = items.map((entry) => entry.position);
    expect([...positions].sort()).toEqual(positions);
    expect(mocks.post).toHaveBeenCalledWith("/api/v1/playlists/{id}/items", {
      params: { path: { id: "p1" } },
      body: {
        trackIds,
        itemIds: items.slice(3).map((entry) => entry.id),
      },
    });
    pending.resolve({ data: items.slice(3) });
    const result = await promise;
    expect(result?.length).toBe(300);
  });

  test("rolls back added tracks on error", async () => {
    mocks.post.mockRejectedValue(new Error("nope"));
    const result = await addPlaylistItems("p1", ["t1", "t2"]);
    expect(result).toBeNull();
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi1", "pi2", "pi3"]);
    expect(mocks.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Couldn't add tracks" }),
    );
  });

  test("addTracksToPlaylist offers an undo toast that removes the items", async () => {
    const added = item("pi9", "p1", "t2", "00000004");
    mocks.post.mockResolvedValueOnce({ data: [added] });
    mocks.post.mockResolvedValueOnce({ data: undefined });
    const result = await addTracksToPlaylist(["t2"], "p1");
    expect(result).toEqual([added]);
    const call = mocks.toast.mock.calls.find(
      (args) => (args[0] as { title?: string }).title === "Added 1 track to Road trip",
    );
    expect(call).toBeDefined();
    const options = call![0] as { action?: { label: string; onClick: () => void } };
    expect(options.action?.label).toBe("Undo");
    options.action?.onClick();
    expect(store.getPlaylistItems("p1").some((entry) => entry.id === "pi9")).toBe(false);
    await Promise.resolve();
    expect(mocks.post).toHaveBeenLastCalledWith("/api/v1/playlists/{id}/items/remove", {
      params: { path: { id: "p1" } },
      body: { itemIds: ["pi9"] },
    });
  });

  test("removes items optimistically and rolls back", async () => {
    const pending = deferred<{ data: undefined }>();
    mocks.post.mockReturnValue(pending.promise);
    const promise = removePlaylistItems("p1", ["pi1", "pi2"]);
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi3"]);
    pending.reject(new Error("failed"));
    expect(await promise).toBe(false);
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi1", "pi2", "pi3"]);
  });

  test("moves items optimistically and rolls back", async () => {
    const pending = deferred<{ data: PlaylistItem[] }>();
    mocks.post.mockReturnValue(pending.promise);
    const promise = movePlaylistItems("p1", ["pi3"], null);
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi3", "pi1", "pi2"]);
    pending.reject(new Error("failed"));
    expect(await promise).toBe(false);
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi1", "pi2", "pi3"]);
  });

  test("moves a multi-selection after an anchor", async () => {
    mocks.post.mockResolvedValue({
      data: [
        item("pi1", "p1", "t1", "00000003"),
        item("pi3", "p1", "t3", "00000004"),
      ],
    });
    expect(await movePlaylistItems("p1", ["pi1", "pi3"], "pi2")).toBe(true);
    expect(store.getPlaylistItems("p1").map((entry) => entry.id)).toEqual(["pi2", "pi1", "pi3"]);
    expect(mocks.post).toHaveBeenCalledWith("/api/v1/playlists/{id}/items/move", {
      params: { path: { id: "p1" } },
      body: { itemIds: ["pi1", "pi3"], afterItemId: "pi2" },
    });
  });
});

describe("like mutations", () => {
  test("likes optimistically and rolls back on failure", async () => {
    const pending = deferred<{ data: Like }>();
    mocks.put.mockReturnValue(pending.promise);
    const promise = setLike("track", "t1", true);
    expect(store.isLiked("track", "t1")).toBe(true);
    pending.reject(new Error("offline"));
    expect(await promise).toBe(false);
    expect(store.isLiked("track", "t1")).toBe(false);
    expect(mocks.toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Couldn't like item" }),
    );
  });

  test("unlikes optimistically and restores on failure", async () => {
    store.applyChanges([
      {
        entity: "like",
        op: "upsert",
        id: "track:t1",
        data: { kind: "track", itemId: "t1", createdAt: 1 },
      },
    ]);
    const pending = deferred<{ data: undefined }>();
    mocks.delete.mockReturnValue(pending.promise);
    const promise = setLike("track", "t1", false);
    expect(store.isLiked("track", "t1")).toBe(false);
    pending.reject(new Error("offline"));
    expect(await promise).toBe(false);
    expect(store.isLiked("track", "t1")).toBe(true);
  });
});

describe("history grouping", () => {
  test("groups plays by local day with Today and Yesterday labels", () => {
    const now = new Date(2026, 11, 14, 12, 0, 0).getTime();
    const today = new Date(2026, 11, 14, 10, 0, 0).getTime();
    const yesterday = new Date(2026, 11, 13, 22, 0, 0).getTime();
    const older = new Date(2026, 11, 10, 8, 0, 0).getTime();
    const rows = groupHistory(
      [
        { id: "b", trackId: "t2", startedAt: today, playedMs: 1000, completed: true },
        { id: "a", trackId: "t1", startedAt: today - 1000, playedMs: 1000, completed: false },
        { id: "c", trackId: "t3", startedAt: yesterday, playedMs: 1000, completed: true },
        { id: "d", trackId: "t1", startedAt: older, playedMs: 1000, completed: true },
      ],
      now,
    );
    expect(rows.map((row) => (row.type === "header" ? `H:${row.label}` : row.item.id))).toEqual([
      "H:Today",
      "b",
      "a",
      "H:Yesterday",
      "c",
      expect.stringMatching(/^H:/),
      "d",
    ]);
  });
});
