import { expect, test } from "vitest";
import type { AudioApi } from "./api";
import { LocalController } from "./local-controller";
import type { AlbumDetail, PlayReport, Track } from "./types";
import { steadyProfile } from "./fixtures/dj";
import { loopingBeats } from "./fixtures/eternal";

function makeWave(seconds: number, rate: number, beat: boolean): { url: string; bytes: Uint8Array; durationMs: number } {
  const frames = Math.round(seconds * rate);
  const bytes = new Uint8Array(44 + frames * 2);
  const view = new DataView(bytes.buffer);
  const writeAscii = (offset: number, text: string) => {
    for (let index = 0; index < text.length; index++) {
      view.setUint8(offset + index, text.charCodeAt(index));
    }
  };
  writeAscii(0, "RIFF");
  view.setUint32(4, 36 + frames * 2, true);
  writeAscii(8, "WAVE");
  writeAscii(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  writeAscii(36, "data");
  view.setUint32(40, frames * 2, true);
  for (let frame = 0; frame < frames; frame++) {
    const t = frame / rate;
    const phase = beat ? (t % 0.5) : t;
    const envelope = beat ? Math.exp(-phase * 18) : 1;
    const sample = Math.sin(2 * Math.PI * 440 * phase) * envelope * 0.25;
    view.setInt16(44 + frame * 2, Math.round(sample * 32767), true);
  }
  const blob = new Blob([bytes], { type: "audio/wav" });
  return { url: URL.createObjectURL(blob), bytes, durationMs: seconds * 1000 };
}

function makeTrack(id: string, durationMs: number): Track {
  return {
    id,
    albumId: "album-1",
    artistIds: ["artist-1"],
    title: `Track ${id}`,
    sortTitle: `Track ${id}`,
    discNo: 1,
    trackNo: 1,
    durationMs,
    format: "wav",
    sampleRate: 44100,
    channels: 1,
    contentHash: crypto.randomUUID(),
    artworkId: null,
    hasLyrics: false,
    replayGain: {},
    addedAt: 1,
    updatedAt: 1,
  };
}

function makeApi(
  tracks: Map<string, { track: Track; wave: ReturnType<typeof makeWave> }>,
  reports: PlayReport[] = [],
): AudioApi {
  const album: AlbumDetail = {
    album: {
      id: "album-1",
      title: "Album",
      sortTitle: "Album",
      artistId: "artist-1",
      createdAt: 1,
      updatedAt: 1,
    },
    artist: {
      id: "artist-1",
      name: "Artist",
      sortName: "Artist",
      createdAt: 1,
      updatedAt: 1,
    },
    tracks: [...tracks.values()].map((entry) => entry.track),
  };
  return {
    fetchTrack: (id) => {
      const entry = tracks.get(id);
      if (entry === undefined) return Promise.reject(new Error("missing track"));
      return Promise.resolve(entry.track);
    },
    fetchAlbum: () => Promise.resolve(album),
    fetchAudio: (track) => {
      const entry = tracks.get(track.id);
      if (entry === undefined) return Promise.reject(new Error("missing audio"));
      return Promise.resolve(entry.wave.bytes.slice().buffer);
    },
    audioUrl: (track) => tracks.get(track.id)?.wave.url ?? "",
    artworkUrl: () => "",
    fetchEternal: () => Promise.resolve(loopingBeats(8)),
    fetchMix: () => Promise.reject(new Error("no analysis")),
    fetchLyrics: () => Promise.reject(new Error("no lyrics")),
    reportPlay: (report) => {
      reports.push(report);
      return Promise.resolve();
    },
    fetchMe: () =>
      Promise.resolve({
        user: { id: "user-1", username: "dev", role: "user" },
        device: {
          id: "device-1",
          name: "browser",
          client: "web",
          createdAt: 1,
          lastSeenAt: 1,
          current: true,
        },
      }),
  };
}

async function waitFor(
  predicate: () => boolean,
  timeoutMs = 6000,
  detail?: () => string,
): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (!predicate()) {
    if (Date.now() > deadline) {
      throw new Error(`timed out waiting for engine state ${detail?.() ?? ""}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
}

test("engine fast-starts, switches to the decoded buffer, pauses, seeks and advances", async () => {
  const waveA = makeWave(3, 44100, false);
  const waveB = makeWave(3, 44100, false);
  const reportList: PlayReport[] = [];
  const tracks = new Map([
    ["track-a", { track: makeTrack("track-a", 3000), wave: waveA }],
    ["track-b", { track: makeTrack("track-b", 3000), wave: waveB }],
  ]);
  const controller = new LocalController({
    api: makeApi(tracks, reportList),
    reportPlays: false,
  });
  controller.playQueue(["track-a", "track-b"], 0);
  await waitFor(
    () => {
      const state = controller.getState();
      return state.playing && !state.buffering && controller.position().positionMs > 80;
    },
    6000,
    () => JSON.stringify({ state: controller.getState(), position: controller.position() }),
  );
  const firstPosition = controller.position().positionMs;
  await new Promise((resolve) => setTimeout(resolve, 150));
  expect(controller.position().positionMs).toBeGreaterThan(firstPosition);

  controller.pause();
  expect(controller.getState().playing).toBe(false);
  const pausedPosition = controller.position().positionMs;
  await new Promise((resolve) => setTimeout(resolve, 120));
  expect(controller.position().positionMs).toBeCloseTo(pausedPosition, -1);

  controller.seek(2000);
  expect(controller.position().positionMs).toBeGreaterThan(1950);
  controller.play();
  expect(controller.getState().playing).toBe(true);

  controller.next();
  await waitFor(() => controller.getState().trackId === "track-b" && controller.getState().playing);
  expect(controller.getState().queue.index).toBe(1);
  controller.destroy();
  URL.revokeObjectURL(waveA.url);
  URL.revokeObjectURL(waveB.url);
});

test("engine enters eternal mode, reports beats, leaves it linearly and restarts on next", async () => {
  const wave = makeWave(4, 44100, true);
  const tracks = new Map([
    ["track-e", { track: makeTrack("track-e", 4000), wave }],
    ["track-f", { track: makeTrack("track-f", 4000), wave }],
  ]);
  const controller = new LocalController({ api: makeApi(tracks), reportPlays: false });
  controller.playQueue(["track-e", "track-f"], 0);
  await waitFor(() => controller.position().positionMs > 100);
  controller.setEternal(true);
  expect(controller.getState().eternal.enabled).toBe(true);
  await waitFor(() => controller.getState().eternal.status === "ready", 8000);
  expect(controller.getState().eternal.status).toBe("ready");
  expect(controller.getState().eternal.beat).toBeGreaterThanOrEqual(0);
  await waitFor(() => controller.getState().eternal.beat !== undefined);
  controller.next();
  await waitFor(
    () => controller.getState().trackId === "track-f" && controller.getState().queue.index === 1,
    8000,
    () => JSON.stringify(controller.getState()),
  );
  expect(controller.getState().eternal.enabled).toBe(true);
  await waitFor(() => controller.getState().eternal.status === "ready", 8000);
  controller.setEternal(false);
  expect(controller.getState().eternal.enabled).toBe(false);
  expect(controller.getState().eternal.status).toBe("off");
  const before = controller.position().positionMs;
  await new Promise((resolve) => setTimeout(resolve, 150));
  expect(controller.position().positionMs).toBeGreaterThan(before);
  controller.destroy();
  URL.revokeObjectURL(wave.url);
});

test("eternal mode is ready before the audio is decoded", async () => {
  const wave = makeWave(4, 44100, true);
  const base = makeApi(new Map([["slow", { track: makeTrack("slow", 4000), wave }]]));
  const api: AudioApi = { ...base, fetchAudio: () => new Promise(() => undefined) };
  const controller = new LocalController({ api, reportPlays: false });
  controller.playQueue(["slow"], 0);
  await waitFor(() => controller.position().positionMs > 100);
  controller.setEternal(true);
  await waitFor(() => controller.getState().eternal.status === "ready");
  const beat = controller.getState().eternal.beat ?? 0;
  await waitFor(() => (controller.getState().eternal.beat ?? 0) > beat);
  controller.destroy();
  URL.revokeObjectURL(wave.url);
});

test("long tracks play through the element and eternal mode is unavailable", async () => {
  const wave = makeWave(1, 44100, false);
  const track = { ...makeTrack("long", 16 * 60 * 1000), format: "wav" };
  const tracks = new Map([["long", { track, wave }]]);
  const base = makeApi(tracks);
  let audioFetches = 0;
  const api: AudioApi = {
    ...base,
    fetchAudio: (requested) => {
      audioFetches += 1;
      return base.fetchAudio(requested);
    },
  };
  const controller = new LocalController({ api, reportPlays: false });
  controller.playQueue(["long"], 0);
  await waitFor(() => controller.getState().playing && controller.position().positionMs > 20);
  controller.setEternal(true);
  expect(controller.getState().eternal.status).toBe("unavailable");
  expect(audioFetches).toBe(0);
  controller.destroy();
  URL.revokeObjectURL(wave.url);
});

test("engine retries a failed decode once, shows the error and skips the track", async () => {
  const badWave = makeWave(3, 44100, false);
  const goodWave = makeWave(3, 44100, false);
  const tracks = new Map([
    ["bad", { track: makeTrack("bad", 3000), wave: badWave }],
    ["good", { track: makeTrack("good", 3000), wave: goodWave }],
  ]);
  const base = makeApi(tracks);
  let badFetches = 0;
  const api: AudioApi = {
    ...base,
    fetchAudio: (track) => {
      if (track.id === "bad") {
        badFetches += 1;
        return Promise.reject(new Error("decode failed"));
      }
      return base.fetchAudio(track);
    },
  };
  const controller = new LocalController({ api, reportPlays: false, crossfadeSeconds: 3 });
  controller.playQueue(["bad", "good"], 0);
  await waitFor(
    () => controller.getState().trackId === "good" && controller.getState().playing,
    6000,
    () => JSON.stringify(controller.getState()),
  );
  expect(badFetches).toBe(2);
  expect(controller.getState().error).toContain("decode failed");
  expect(controller.getState().queue.index).toBe(1);
  controller.destroy();
  URL.revokeObjectURL(badWave.url);
  URL.revokeObjectURL(goodWave.url);
});

test("engine reports a play when a track is left after half its length", async () => {
  const wave = makeWave(0.8, 44100, false);
  const tracks = new Map([
    ["short-a", { track: makeTrack("short-a", 800), wave }],
    ["short-b", { track: makeTrack("short-b", 800), wave }],
  ]);
  const reports: PlayReport[] = [];
  const controller = new LocalController({
    api: makeApi(tracks, reports),
    reportPlays: true,
  });
  controller.playQueue(["short-a", "short-b"], 0);
  await waitFor(() => controller.position().positionMs > 450);
  controller.next();
  await waitFor(() => reports.length === 1);
  expect(reports[0]?.trackId).toBe("short-a");
  expect(reports[0]?.completed).toBe(false);
  expect(reports[0]?.playedMs).toBeGreaterThanOrEqual(400);
  controller.destroy();
  URL.revokeObjectURL(wave.url);
});

test("auto DJ mixes into the next song, survives a seek and hands back a normal player", async () => {
  const wave = makeWave(48, 22050, true);
  const tracks = new Map(
    ["dj-a", "dj-b", "dj-c"].map((id) => [id, { track: makeTrack(id, 48_000), wave }] as const),
  );
  const reports: PlayReport[] = [];
  const api: AudioApi = { ...makeApi(tracks, reports), fetchMix: () => Promise.resolve(steadyProfile(200, 40)) };
  const controller = new LocalController({ api });
  const detail = (): string => JSON.stringify(controller.getState());
  controller.playQueue(["dj-a", "dj-b", "dj-c"], 0);
  controller.dj.setEnabled(true);
  await waitFor(() => controller.getState().dj.status === "ready", 6000, detail);
  expect(controller.getState().dj).toMatchObject({ from: "dj-a", to: "dj-b" });
  controller.dj.choose({ style: "blend", length: "short" });
  controller.dj.mixNow();
  await waitFor(() => controller.getState().dj.status === "mixing", 6000, detail);
  controller.seek(5000);
  expect(controller.getState().trackId).toBe("dj-a");
  expect(controller.position().positionMs).toBeCloseTo(5000, -3);
  controller.dj.choose({ style: "cut" });
  controller.dj.mixNow();
  await waitFor(() => controller.getState().trackId === "dj-b", 8000, detail);
  expect(controller.getState().queue.index).toBe(1);
  await waitFor(() => controller.getState().dj.to === "dj-c" && controller.getState().dj.status === "ready", 8000, detail);
  await waitFor(() => reports.length === 1);
  expect(reports[0]).toMatchObject({ trackId: "dj-a", completed: true });
  const before = controller.position().positionMs;
  controller.dj.setEnabled(false);
  expect(controller.getState().dj.status).toBe("off");
  expect(Math.abs(controller.position().positionMs - before)).toBeLessThan(100);
  await waitFor(() => controller.position().positionMs > before + 200);
  controller.dj.setEnabled(true);
  controller.setEternal(true);
  expect(controller.getState().dj.enabled).toBe(false);
  controller.destroy();
  URL.revokeObjectURL(wave.url);
}, 30_000);
