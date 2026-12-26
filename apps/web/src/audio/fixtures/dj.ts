import { AutoDj, type DjHost, type Playing } from "../dj/auto-dj";
import { Booth } from "../dj/booth";
import { Deck } from "../dj/deck";
import { loadMixPlanner } from "../dj/planner";
import type { DjControls, Profile } from "../dj/types";
import type { QueueItem, Track } from "../types";

const TICK_SECONDS = 0.05;
const TICK_FRAMES = 128;

export const stillDj: DjControls = {
  setEnabled: () => undefined,
  mixNow: () => undefined,
  keepGoing: () => false,
  choose: () => undefined,
  turn: () => undefined,
  crossfade: () => undefined,
  release: () => undefined,
  read: () => ({ elapsed: null, from: null, to: null }),
};

export interface Song {
  track: Track;
  profile: Profile;
  buffer: AudioBuffer;
}

export function steadyProfile(tempo: number, bars: number): Profile {
  const beats = Array.from({ length: bars * 4 }, (_, beat) => (beat * 60) / tempo);
  return {
    duration: (bars * 240) / tempo,
    tempo,
    steady: true,
    key: { pitch: 0, minor: false },
    beats,
    firstBar: 0,
    introEnd: 16,
    outroStart: bars * 4 - 16,
    sections: Array.from({ length: Math.floor(bars / 8) }, (_, section) => section * 32),
    drops: [Math.floor(bars / 2) * 4],
    breaks: [],
    energy: Array.from({ length: bars }, () => 0.8),
    loops: [],
  };
}

export interface Rendering {
  audio: AudioBuffer;
  dj: AutoDj;
  heard: string[];
  dropped: string[];
}

export async function renderMix(
  songs: readonly Song[],
  seconds: number,
  { position = 0, at = () => undefined }: { position?: number; at?: (time: number, dj: AutoDj) => void } = {},
): Promise<Rendering> {
  const sampleRate = songs[0]?.buffer.sampleRate ?? 44_100;
  const context = new OfflineAudioContext(2, Math.round(seconds * sampleRate), sampleRate);
  const booth = new Booth(context, context.destination);
  const queue: QueueItem[] = songs.map(({ track }) => ({ id: `item-${track.id}`, trackId: track.id }));
  const song = (id: string): Song => {
    const found = songs.find(({ track }) => track.id === id);
    if (found === undefined) throw new Error(`no song ${id}`);
    return found;
  };
  let index = 0;
  let current: Playing | null = null;
  let incoming: Playing | null = null;
  let leaving: Playing | null = null;
  const heard: string[] = [];
  const dropped: string[] = [];
  const host: DjHost = {
    booth: () => booth,
    loadPlanner: loadMixPlanner,
    playing: () => current,
    current: () => current?.track ?? null,
    next: () => queue[index + 1] ?? null,
    skip: () => undefined,
    isMixable: () => true,
    isQueued: () => true,
    loadTrack: (id) => Promise.resolve(song(id).track),
    loadProfile: (id) => Promise.resolve(song(id).profile),
    loadSungLines: () => Promise.resolve([]),
    loadBuffer: (track) => Promise.resolve(song(track.id).buffer),
    fail: (item, error) => {
      throw new Error(`${item.id} failed: ${String(error)}`);
    },
    bringIn: (playing) => {
      incoming = playing;
    },
    handOver: () => {
      leaving = current;
      current = incoming;
      index += 1;
      if (current !== null) heard.push(current.track.id);
    },
    sendAway: () => {
      if (incoming !== null) dropped.push(incoming.track.id);
      incoming?.deck.dispose();
      incoming = null;
    },
    retire: () => {
      leaving?.deck.dispose();
      leaving = null;
    },
    changed: () => undefined,
  };
  const dj = new AutoDj(host);
  const first = songs[0];
  if (first !== undefined) {
    const deck = new Deck(booth, first.buffer);
    deck.play(0, 0);
    deck.play(0, position);
    current = { itemId: queue[0]?.id ?? "", track: first.track, deck };
    heard.push(first.track.id);
  }
  dj.setEnabled(true);
  dj.tick();
  await new Promise((resolve) => setTimeout(resolve, 500));
  const step = Math.round((TICK_SECONDS * sampleRate) / TICK_FRAMES) * TICK_FRAMES;
  for (let frame = step; frame < context.length; frame += step) {
    const time = frame / sampleRate;
    void context.suspend(time).then(async () => {
      at(time, dj);
      dj.tick();
      await new Promise((resolve) => setTimeout(resolve));
      await context.resume();
    });
  }
  return { audio: await context.startRendering(), dj, heard, dropped };
}
