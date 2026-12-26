import { describe, expect, test } from "vitest";
import { renderMix, steadyProfile, type Song } from "../fixtures/dj";
import { Booth } from "./booth";
import { Deck } from "./deck";
import { matchedGain } from "./loudness";
import { STYLES } from "./types";

const RATE = 44_100;

function tone(seconds: number, frequency: number, amplitude: number): AudioBuffer {
  const buffer = new AudioBuffer({ length: seconds * RATE, numberOfChannels: 1, sampleRate: RATE });
  const samples = buffer.getChannelData(0);
  for (let frame = 0; frame < samples.length; frame++) {
    samples[frame] = amplitude * Math.sin((2 * Math.PI * frequency * frame) / RATE);
  }
  return buffer;
}

function clicks(id: string, tempo: number, bars: number, frequency: number): Song {
  const profile = steadyProfile(tempo, bars);
  const buffer = tone(Math.ceil(profile.duration), frequency, 0.5);
  const samples = buffer.getChannelData(0);
  const beat = 60 / tempo;
  for (let frame = 0; frame < samples.length; frame++) {
    samples[frame] = (samples[frame] ?? 0) * Math.exp(-((frame / RATE) % beat) * 40);
  }
  const track = {
    id,
    albumId: "album",
    artistIds: ["artist"],
    title: id,
    sortTitle: id,
    discNo: 1,
    trackNo: 1,
    durationMs: profile.duration * 1000,
    format: "wav",
    sampleRate: RATE,
    channels: 1,
    contentHash: id,
    artworkId: null,
    hasLyrics: false,
    replayGain: {},
    addedAt: 1,
    updatedAt: 1,
  };
  return { track, profile, buffer };
}

function loudness(audio: AudioBuffer, from: number, seconds: number): number {
  const samples = audio.getChannelData(0).subarray(from * RATE, (from + seconds) * RATE);
  return Math.sqrt(samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length);
}

function peak(audio: AudioBuffer, from = 0, seconds = audio.duration): number {
  const samples = audio.getChannelData(0).subarray(from * RATE, (from + seconds) * RATE);
  return samples.reduce((highest, sample) => Math.max(highest, Math.abs(sample)), 0);
}

function toneLevel(audio: AudioBuffer, frequency: number, at: number): number {
  const samples = audio.getChannelData(0);
  const start = Math.round(at * RATE);
  const length = Math.round(0.004 * RATE);
  let real = 0;
  let imaginary = 0;
  for (let index = 0; index < length; index++) {
    const angle = (2 * Math.PI * frequency * index) / RATE;
    const sample = samples[start + index] ?? 0;
    real += sample * Math.cos(angle);
    imaginary += sample * Math.sin(angle);
  }
  return (2 * Math.hypot(real, imaginary)) / length;
}

function onsets(audio: AudioBuffer, frequency: number, from: number, to: number): number[] {
  const step = 0.002;
  const found: number[] = [];
  let before = toneLevel(audio, frequency, from - step);
  for (let time = from; time < to; time += step) {
    const level = toneLevel(audio, frequency, time);
    const previous = found.at(-1);
    if (level > before * 1.6 && level > 0.02 && (previous === undefined || time - previous > 0.2)) found.push(time);
    before = level;
  }
  return found;
}

describe("a deck", () => {
  test("a song at rest passes unchanged", async () => {
    const context = new OfflineAudioContext(1, 2 * RATE, RATE);
    const booth = new Booth(context, context.destination);
    new Deck(booth, tone(2, 440, 0.5), 1).play(0, 0);
    const audio = await context.startRendering();
    expect(loudness(audio, 0.5, 1)).toBeCloseTo(0.5 / Math.SQRT2, 2);
  });

  test("two loud songs together stay below full scale", async () => {
    const context = new OfflineAudioContext(1, 2 * RATE, RATE);
    const booth = new Booth(context, context.destination);
    for (const frequency of [220, 331]) new Deck(booth, tone(2, frequency, 0.95), 1).play(0, 0);
    expect(peak(await context.startRendering())).toBeLessThanOrEqual(1.05);
  });

  test("jumps and speed changes keep the position exact", async () => {
    const context = new OfflineAudioContext(1, 8 * RATE, RATE);
    const deck = new Deck(new Booth(context, context.destination), tone(20, 440, 0.5), 1);
    deck.play(0.5, 4, [
      [0, 0.95],
      [2.5, 0.95],
      [4.5, 1],
    ]);
    deck.jump({ at: 8, to: 2 });
    const jumpAt = 4.5 + (8 - 4 - 1.9 - 1.95);
    expect(deck.positionAt(2.5)).toBeCloseTo(5.9, 6);
    expect(deck.timeAt(2)).toBeCloseTo(jumpAt, 6);
    expect(deck.positionAt(jumpAt + 1)).toBeCloseTo(3, 6);
  });
});

describe("a mix", () => {
  test("the drums of both songs hit together", async () => {
    const songs = [clicks("a", 120, 40, 2000), clicks("b", 124, 40, 3700)];
    let start: number | null = null;
    const { audio, heard } = await renderMix(songs, 40, {
      position: 20,
      at: (time, dj) => {
        if (time < 0.1) dj.choose({ style: "blend" });
        const { elapsed } = dj.read();
        if (dj.mixing && start === null && elapsed !== null) start = time - elapsed;
        if (!dj.mixing && start === null) dj.mixNow();
      },
    });
    expect(heard).toEqual(["a", "b"]);
    const from = (start ?? 0) + 6;
    const old = onsets(audio, 2000, from, from + 6);
    const fresh = onsets(audio, 3700, from, from + 6);
    expect(fresh.length).toBeGreaterThan(8);
    for (const beat of fresh) {
      expect(Math.min(...old.map((other) => Math.abs(other - beat)))).toBeLessThan(0.006);
    }
  });

  test.concurrent.each(STYLES)("%s never goes silent or clips and leaves the new song untouched", async (style) => {
    const songs = [clicks("a", 120, 40, 2000), clicks("b", 122, 40, 3700)] as const;
    const { audio, dj, heard } = await renderMix(songs, 60, {
      position: 24,
      at: (time, running) => {
        if (time < 0.1) running.choose({ style });
        if (!running.mixing && running.read().from?.position !== undefined && time < 1) running.mixNow();
      },
    });
    expect(heard).toEqual(["a", "b"]);
    expect(dj.mixing).toBe(false);
    expect(peak(audio)).toBeLessThanOrEqual(1.05);
    for (let time = 0; time < 58; time += 1) {
      expect(loudness(audio, time, 1.1), `${style} at ${time}`).toBeGreaterThan(0.01);
    }
    expect(dj.read().from?.knobs).toEqual({ level: 1, low: 0, mid: 0, high: 0, filter: 0, echo: 0, reverb: 0 });
    expect(peak(audio, 57, 2) / (matchedGain(songs[1].buffer) * peak(songs[1].buffer))).toBeCloseTo(1, 1);
  }, 20_000);

  test("moving the crossfader brings in the next song and hands control back", async () => {
    const songs = [clicks("a", 120, 40, 2000), clicks("b", 122, 40, 3700)];
    const { audio, dj, heard } = await renderMix(songs, 40, {
      position: 24,
      at: (time, running) => {
        if (Math.abs(time - 2) < 0.026) running.crossfade(0.2);
        if (Math.abs(time - 12) < 0.026) running.crossfade(0.7);
        if (Math.abs(time - 18) < 0.026) running.release();
      },
    });
    expect(heard).toEqual(["a", "b"]);
    expect(dj.mixing).toBe(false);
    const level = (frequency: number, from: number): number =>
      Math.max(...Array.from({ length: 300 }, (_, step) => toneLevel(audio, frequency, from + step * 0.005)));
    expect(level(2000, 8)).toBeGreaterThan(level(3700, 8) * 2);
    expect(level(3700, 14)).toBeGreaterThan(level(2000, 14) * 1.5);
    expect(level(2000, 34)).toBeLessThan(level(3700, 34) * 0.1);
  }, 20_000);
});
