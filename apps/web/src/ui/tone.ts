import { useEffect, useState, type CSSProperties } from "react";
import { parseJson } from "../api/json";

export interface Tone {
  hue: number;
  strength: number;
}

const STORAGE_KEY = "mukke-tones-v2";
const CACHE_LIMIT = 600;
const SAMPLE_SIZE = 24;
const HUE_BINS = 16;
const MIN_CHROMA = 0.025;
const FULL_CHROMA = 0.11;
const FULL_COVERAGE = 0.15;

const NEUTRAL: Tone = { hue: 0, strength: 0 };

const tones = new Map<string, Tone>(storedTones());
const pending = new Map<string, Promise<Tone | null>>();

function storedTones(): [string, Tone][] {
  try {
    return parseJson<[string, Tone][]>(localStorage.getItem(STORAGE_KEY) ?? "[]");
  } catch {
    return [];
  }
}

function remember(artworkId: string, tone: Tone): void {
  tones.set(artworkId, tone);
  const oldest = tones.keys().next().value;
  if (tones.size > CACHE_LIMIT && oldest !== undefined) tones.delete(oldest);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify([...tones]));
  } catch {
    // Storage may be unavailable.
  }
}

function linear(channel: number): number {
  const value = channel / 255;
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function oklab(red: number, green: number, blue: number): [number, number, number] {
  const r = linear(red);
  const g = linear(green);
  const b = linear(blue);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

export function toneOfPixels(data: Uint8ClampedArray): Tone {
  const bins = Array.from({ length: HUE_BINS }, () => ({ a: 0, b: 0, chroma: 0, pixels: 0 }));
  for (let index = 0; index < data.length; index += 4) {
    const [lightness, a, b] = oklab(data[index] ?? 0, data[index + 1] ?? 0, data[index + 2] ?? 0);
    const chroma = Math.hypot(a, b);
    if (lightness < 0.12 || chroma < MIN_CHROMA) continue;
    const turn = Math.atan2(b, a) / (2 * Math.PI) + 1;
    const bin = bins[Math.floor(turn * HUE_BINS) % HUE_BINS];
    if (bin === undefined) continue;
    bin.a += a;
    bin.b += b;
    bin.chroma += chroma;
    bin.pixels += 1;
  }
  const best = bins.reduce((top, bin) => (bin.chroma > top.chroma ? bin : top));
  if (best.pixels === 0) return NEUTRAL;
  const vividness = Math.min(1, best.chroma / best.pixels / FULL_CHROMA);
  const coverage = Math.min(1, best.pixels / (data.length / 4) / FULL_COVERAGE);
  return {
    hue: Math.round(((Math.atan2(best.b, best.a) * 180) / Math.PI + 360) % 360),
    strength: Math.round(vividness * coverage * 100) / 100,
  };
}

async function extract(artworkId: string): Promise<Tone | null> {
  const image = new Image();
  image.src = `/api/v1/media/artwork/${artworkId}?size=96`;
  try {
    await image.decode();
  } catch {
    return null;
  }
  const canvas = document.createElement("canvas");
  canvas.width = SAMPLE_SIZE;
  canvas.height = SAMPLE_SIZE;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (context === null) return null;
  context.drawImage(image, 0, 0, SAMPLE_SIZE, SAMPLE_SIZE);
  const tone = toneOfPixels(context.getImageData(0, 0, SAMPLE_SIZE, SAMPLE_SIZE).data);
  remember(artworkId, tone);
  return tone;
}

function loadTone(artworkId: string): Promise<Tone | null> {
  let load = pending.get(artworkId);
  if (load === undefined) {
    load = extract(artworkId).finally(() => pending.delete(artworkId));
    pending.set(artworkId, load);
  }
  return load;
}

export function toneStyle({ hue, strength }: Tone): CSSProperties {
  return { "--h": hue, "--nc": strength, "--pc": 0.15 * strength };
}

export function toneOfText(text: string): Tone {
  let hash = 0;
  for (const char of text) hash = (Math.imul(hash, 31) + (char.codePointAt(0) ?? 0)) >>> 0;
  return { hue: hash % 360, strength: 0.75 };
}

export function useArtworkTone(
  artworkId: string | null | undefined,
  name?: string,
): CSSProperties | undefined {
  const id = artworkId ?? null;
  const [loaded, setLoaded] = useState<{ id: string; tone: Tone } | null>(null);
  const tone = id === null ? undefined : (tones.get(id) ?? (loaded?.id === id ? loaded.tone : undefined));
  const known = tone !== undefined;
  useEffect(() => {
    if (id === null || known) return;
    let cancelled = false;
    void loadTone(id).then((next) => {
      if (!cancelled && next !== null) setLoaded({ id, tone: next });
    });
    return () => {
      cancelled = true;
    };
  }, [id, known]);
  if (id === null) return name === undefined ? undefined : toneStyle(toneOfText(name));
  return toneStyle(tone ?? NEUTRAL);
}
