import type { ReplayGain } from "./types";

export const MISSING_REPLAYGAIN_DB = -6;
export const PREAMP_DB = 0;

export function replayGainFactor(replayGain: ReplayGain | null | undefined, albumMode: boolean): number {
  const gainDb = albumMode
    ? (replayGain?.albumGain ?? replayGain?.trackGain)
    : replayGain?.trackGain;
  const peak = albumMode
    ? (replayGain?.albumPeak ?? replayGain?.trackPeak)
    : replayGain?.trackPeak;
  const factor = 10 ** (((gainDb ?? MISSING_REPLAYGAIN_DB) + PREAMP_DB) / 20);
  if (peak !== null && peak !== undefined && peak > 0 && factor * peak > 1) {
    return 1 / peak;
  }
  return factor;
}
