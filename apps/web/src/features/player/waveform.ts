import { useEffect, useState } from "react";
import type { Track } from "../../api/types";

const CACHE_LIMIT = 40;
const MIN_LEVEL = 0.08;
const loaded = new Map<string, Uint8Array>();
const pending = new Map<string, Promise<void>>();

async function request(track: Track): Promise<void> {
  const response = await fetch(`/api/v1/media/tracks/${track.id}/waveform?h=${track.contentHash}`);
  if (!response.ok) return;
  const peaks = new Uint8Array(await response.arrayBuffer());
  loaded.set(track.contentHash, peaks);
  const oldest = loaded.keys().next().value;
  if (loaded.size > CACHE_LIMIT && oldest !== undefined) loaded.delete(oldest);
}

function load(track: Track): Promise<void> {
  const running =
    pending.get(track.contentHash) ??
    request(track).finally(() => pending.delete(track.contentHash));
  pending.set(track.contentHash, running);
  return running;
}

export function useWaveform(track: Track | undefined): Uint8Array | null {
  const [, setVersion] = useState(0);
  const hash = track?.contentHash;
  useEffect(() => {
    if (track === undefined || loaded.has(track.contentHash)) return;
    let cancelled = false;
    load(track)
      .then(() => {
        if (!cancelled) setVersion((version) => version + 1);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [track]);
  return hash === undefined ? null : (loaded.get(hash) ?? null);
}

export function barLevels(peaks: Uint8Array | null, count: number): number[] {
  return Array.from({ length: count }, (_, bar) => {
    if (peaks === null || peaks.length === 0) return MIN_LEVEL;
    const start = Math.floor((bar * peaks.length) / count);
    const end = Math.max(start + 1, Math.floor(((bar + 1) * peaks.length) / count));
    const peak = Math.max(...peaks.subarray(start, end)) / 255;
    return Math.max(MIN_LEVEL, peak ** 1.4);
  });
}

export function waveformMask(
  peaks: Uint8Array | null,
  width: number,
  height: number,
  bar: number,
  gap: number,
): string {
  const count = Math.max(1, Math.floor((width + gap) / (bar + gap)));
  const step = (width + gap) / count;
  const path = barLevels(peaks, count)
    .map((level, index) => {
      const size = Math.max(bar, level * height);
      return `M${(index * step).toFixed(1)} ${((height - size) / 2).toFixed(1)}h${bar}v${size.toFixed(1)}h-${bar}z`;
    })
    .join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}"><path d="${path}"/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}
