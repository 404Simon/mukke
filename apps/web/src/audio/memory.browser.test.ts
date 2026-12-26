import { expect, test } from "vitest";
import type { AudioApi } from "./api";
import { LocalController } from "./local-controller";
import type { AlbumDetail, Track } from "./types";
import { loopingBeats } from "./fixtures/eternal";

const SAMPLE_RATE = 44_100;
const TRACK_SECONDS = 240;
const FRAMES = SAMPLE_RATE * TRACK_SECONDS;
const CHANNELS = 2;
const SINGLE_BYTES = FRAMES * CHANNELS * 4;
const TWO_TRACK_LIMIT = 2 * 106_000_000;

function makeBeatBuffer(generator: OfflineAudioContext): AudioBuffer {
  const buffer = generator.createBuffer(CHANNELS, FRAMES, SAMPLE_RATE);
  const pattern = new Float32Array(SAMPLE_RATE / 2);
  for (let frame = 0; frame < pattern.length; frame++) {
    const phase = frame / SAMPLE_RATE;
    const envelope = Math.exp(-phase * 18);
    pattern[frame] = Math.sin(2 * Math.PI * 440 * phase) * envelope * 0.25;
  }
  for (let channel = 0; channel < CHANNELS; channel++) {
    const data = buffer.getChannelData(channel);
    for (let offset = 0; offset < FRAMES; offset += pattern.length) {
      data.set(pattern, offset);
    }
  }
  return buffer;
}

function makeTinyWaveUrl(): string {
  const rate = 8000;
  const frames = 800;
  const bytes = new Uint8Array(44 + frames * 2);
  const view = new DataView(bytes.buffer);
  const ascii = (offset: number, text: string) => {
    for (let index = 0; index < text.length; index++) {
      view.setUint8(offset + index, text.charCodeAt(index));
    }
  };
  ascii(0, "RIFF");
  view.setUint32(4, 36 + frames * 2, true);
  ascii(8, "WAVE");
  ascii(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  ascii(36, "data");
  view.setUint32(40, frames * 2, true);
  return URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
}

function makeApi(ids: string[], audioUrl: string): AudioApi {
  const tracks = new Map<string, Track>();
  const albumTracks: Track[] = [];
  for (const id of ids) {
    const track: Track = {
      id,
      albumId: "album-1",
      artistIds: ["artist-1"],
      title: `Five Minutes ${id}`,
      sortTitle: `Five Minutes ${id}`,
      discNo: 1,
      trackNo: 1,
      durationMs: TRACK_SECONDS * 1000,
      format: "wav",
      sampleRate: SAMPLE_RATE,
      channels: CHANNELS,
      contentHash: `hash-${id}`,
      artworkId: null,
      hasLyrics: false,
      replayGain: {},
      addedAt: 1,
      updatedAt: 1,
    };
    tracks.set(id, track);
    albumTracks.push(track);
  }
  const album: AlbumDetail = {
    album: {
      id: "album-1",
      title: "Long Album",
      sortTitle: "Long Album",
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
    tracks: albumTracks,
  };
  return {
    fetchTrack: (id) => {
      const track = tracks.get(id);
      return track === undefined
        ? Promise.reject(new Error("missing track"))
        : Promise.resolve(track);
    },
    fetchAlbum: () => Promise.resolve(album),
    fetchAudio: () => Promise.resolve(new ArrayBuffer(1)),
    audioUrl: () => audioUrl,
    artworkUrl: () => "",
    fetchEternal: () => Promise.resolve(loopingBeats(TRACK_SECONDS * 2)),
    fetchMix: () => Promise.reject(new Error("no analysis")),
    fetchLyrics: () => Promise.reject(new Error("no lyrics")),
    reportPlay: () => Promise.resolve(),
    fetchMe: () => Promise.resolve(null),
  };
}

async function waitFor(
  predicate: () => boolean,
  timeoutMs = 10_000,
  detail?: () => string,
): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (!predicate()) {
    if (Date.now() > deadline) {
      throw new Error(`timed out waiting for engine state ${detail?.() ?? ""}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}

test(
  "decoded audio held stays at or below two tracks",
  async () => {
    const ids = ["m0", "m1", "m2", "m3"];
    const audioUrl = makeTinyWaveUrl();
    const context = new AudioContext({ sampleRate: SAMPLE_RATE });
    const generator = new OfflineAudioContext(CHANNELS, 1, SAMPLE_RATE);
    context.decodeAudioData = (() => Promise.resolve(makeBeatBuffer(generator))) as AudioContext["decodeAudioData"];
    const controller = new LocalController({
      api: makeApi(ids, audioUrl),
      context,
      reportPlays: false,
      crossfadeSeconds: 3,
    });
    let maxHeld = 0;
    const sample = () => {
      maxHeld = Math.max(maxHeld, controller.decodedBytes());
    };
    const timer = window.setInterval(sample, 2);
    const seen = new Set<string>();
    const unsubscribe = controller.subscribe((state) => {
      if (state.trackId !== null) seen.add(state.trackId);
    });
    try {
      controller.playQueue(ids, 0, "Long Album");
      await waitFor(() => controller.getState().trackId === "m0" && controller.position().positionMs > 50);
      await waitFor(() => controller.decodedBytes() === SINGLE_BYTES);
      expect(controller.decodedBytes()).toBe(SINGLE_BYTES);

      controller.seek(TRACK_SECONDS * 1000 - 29_000);
      await waitFor(() => controller.decodedBytes() === SINGLE_BYTES * 2);
      expect(controller.decodedBytes()).toBe(SINGLE_BYTES * 2);
      sample();
      expect(maxHeld).toBe(SINGLE_BYTES * 2);
      expect(maxHeld).toBeLessThanOrEqual(TWO_TRACK_LIMIT);

      controller.setEternal(true);
      expect(controller.decodedBytes()).toBe(SINGLE_BYTES);
      await waitFor(() => controller.getState().eternal.status === "ready", 10_000);
      expect(controller.decodedBytes()).toBe(SINGLE_BYTES);

      controller.setEternal(false);
      await waitFor(() => controller.decodedBytes() === SINGLE_BYTES * 2);

      for (let index = 0; index < ids.length - 1; index++) {
        if (index > 0) {
          controller.seek(TRACK_SECONDS * 1000 - 29_000);
          await waitFor(() => controller.decodedBytes() === SINGLE_BYTES * 2);
        }
        controller.seek(TRACK_SECONDS * 1000 - 300);
        await waitFor(
          () => controller.getState().queue.index === index + 1,
          10_000,
          () => JSON.stringify({ state: controller.getState(), bytes: controller.decodedBytes() }),
        );
        await waitFor(() => controller.decodedBytes() === SINGLE_BYTES);
      }

      sample();
      expect(seen).toEqual(new Set(ids));
      expect(maxHeld).toBeLessThanOrEqual(TWO_TRACK_LIMIT);
      expect(maxHeld).toBe(SINGLE_BYTES * 2);
    } finally {
      window.clearInterval(timer);
      unsubscribe();
      controller.destroy();
      URL.revokeObjectURL(audioUrl);
    }
  },
  30_000,
);
