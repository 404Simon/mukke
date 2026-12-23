import type { EternalOptions, PlayerController, ReplayGainMode } from "./types";

export interface AudioPreferences {
  replayGain: ReplayGainMode;
  crossfadeSeconds: number;
  eternalThreshold: number | null;
  autoplay: boolean;
}

const KEYS = {
  replayGain: "mukke-replaygain",
  crossfade: "mukke-crossfade",
  eternalThreshold: "mukke-eternal-threshold",
  autoplay: "mukke-autoplay",
} as const;

const REPLAY_GAIN_MODES: readonly ReplayGainMode[] = ["track", "album", "auto", "off"];

export const DEFAULT_AUDIO_PREFERENCES: AudioPreferences = {
  replayGain: "auto",
  crossfadeSeconds: 0,
  eternalThreshold: null,
  autoplay: true,
};

export const MAX_CROSSFADE_SECONDS = 12;

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function parseReplayGain(value: string | null): ReplayGainMode {
  if (value !== null && (REPLAY_GAIN_MODES as readonly string[]).includes(value)) {
    return value as ReplayGainMode;
  }
  return DEFAULT_AUDIO_PREFERENCES.replayGain;
}

function parseCrossfade(value: string | null): number {
  const parsed = value === null ? Number.NaN : Number(value);
  if (!Number.isFinite(parsed)) return DEFAULT_AUDIO_PREFERENCES.crossfadeSeconds;
  return Math.max(0, Math.min(MAX_CROSSFADE_SECONDS, parsed));
}

function parseThreshold(value: string | null): number | null {
  if (value === null || value.trim() === "") return null;
  const parsed = Number(value);
  if (!Number.isFinite(parsed)) return null;
  return Math.max(0, Math.min(1, parsed));
}

export function readAudioPreferences(): AudioPreferences {
  const store = storage();
  if (store === null) return { ...DEFAULT_AUDIO_PREFERENCES };
  let replayGain: string | null = null;
  let crossfade: string | null = null;
  let threshold: string | null = null;
  let autoplay: string | null = null;
  try {
    replayGain = store.getItem(KEYS.replayGain);
    crossfade = store.getItem(KEYS.crossfade);
    threshold = store.getItem(KEYS.eternalThreshold);
    autoplay = store.getItem(KEYS.autoplay);
  } catch {
    return { ...DEFAULT_AUDIO_PREFERENCES };
  }
  return {
    replayGain: parseReplayGain(replayGain),
    crossfadeSeconds: parseCrossfade(crossfade),
    eternalThreshold: parseThreshold(threshold),
    autoplay: autoplay !== "off",
  };
}

export function updateAudioPreferences(patch: Partial<AudioPreferences>): AudioPreferences {
  const merged = { ...readAudioPreferences(), ...patch };
  const next: AudioPreferences = {
    replayGain: parseReplayGain(merged.replayGain),
    crossfadeSeconds: parseCrossfade(String(merged.crossfadeSeconds)),
    eternalThreshold:
      merged.eternalThreshold === null ? null : parseThreshold(String(merged.eternalThreshold)),
    autoplay: merged.autoplay,
  };
  const store = storage();
  if (store !== null) {
    try {
      store.setItem(KEYS.replayGain, next.replayGain);
      store.setItem(KEYS.crossfade, String(next.crossfadeSeconds));
      if (next.eternalThreshold === null) store.removeItem(KEYS.eternalThreshold);
      else store.setItem(KEYS.eternalThreshold, String(next.eternalThreshold));
      store.setItem(KEYS.autoplay, next.autoplay ? "on" : "off");
    } catch {
      return next;
    }
  }
  return next;
}

export function applyAudioPreferences(
  controller: Pick<PlayerController, "setReplayGain" | "setCrossfade" | "setEternalOptions">,
): AudioPreferences {
  const preferences = readAudioPreferences();
  controller.setReplayGain(preferences.replayGain);
  controller.setCrossfade(preferences.crossfadeSeconds);
  const options: EternalOptions =
    preferences.eternalThreshold === null ? {} : { threshold: preferences.eternalThreshold };
  controller.setEternalOptions(options);
  return preferences;
}
