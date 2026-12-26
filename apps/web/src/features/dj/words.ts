import type { DjState, Knob, Length, Play, Reason, Style, Transition } from "../../audio";

export const STYLE_WORDS: Record<Style, { name: string; description: string }> = {
  blend: { name: "Long blend", description: "Both songs play together while the bass changes hands." },
  sweep: { name: "Filter sweep", description: "A filter closes the old song and opens up the new one." },
  swap: { name: "Bass swap", description: "The bass jumps from one song to the other in a single beat." },
  tease: { name: "Teaser", description: "A short piece of the next song repeats until it takes over." },
  loop: { name: "Loop", description: "The old song keeps looping while the new one builds on top." },
  echo: { name: "Echo out", description: "The old song echoes away and the new one starts right on time." },
  roll: { name: "Build-up", description: "The beat repeats faster and faster, then the new song drops." },
  brake: { name: "Record stop", description: "The old song slows down like a stopped record." },
  wash: { name: "Reverb wash", description: "The old song dissolves into space while the new one fades in." },
  cut: { name: "Hard cut", description: "The new song takes over exactly on the beat." },
  double: { name: "Double drop", description: "Both songs drop at the same moment and play as one." },
  chop: { name: "Trading bars", description: "The songs take turns, faster and faster, until the new one wins." },
};

export const PLAY_WORDS: Record<Play, string> = { highlights: "The best parts", most: "Most of it" };

export const LENGTH_WORDS: Record<Length, string> = { short: "Short", normal: "Normal", long: "Long" };

export const KNOB_WORDS: Record<Exclude<Knob, "level">, { name: string; min: number }> = {
  low: { name: "Bass", min: -1 },
  mid: { name: "Mids", min: -1 },
  high: { name: "Highs", min: -1 },
  filter: { name: "Filter", min: -1 },
  echo: { name: "Echo", min: 0 },
  reverb: { name: "Reverb", min: 0 },
};

const REASON_WORDS: Record<Reason, string> = {
  tempoFits: "the tempos fit",
  keysFit: "the melodies match",
  singingDone: "the singing is over",
  dropSwap: "the build-up of this song leads into the drop of the next",
  dropOver: "the big part of this song is over",
  landsOnDrop: "the next song drops right there",
  newSection: "a new part begins",
  energyRises: "the next song turns it up",
  energyFalls: "the next song calms things down",
  endsAbruptly: "the old song ends suddenly",
  quietMoment: "the old song gets quiet",
};

const MOST_REASONS = 3;
const list = new Intl.ListFormat("en");

export function reasonSentence({ reasons }: Transition): string | null {
  if (reasons.length === 0) return null;
  return `Picked because ${list.format(reasons.slice(0, MOST_REASONS).map((reason) => REASON_WORDS[reason]))}.`;
}

export function countdown(seconds: number): string {
  const left = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
}

export function headline({ status, held }: DjState, elapsed: number | null): string {
  if (held) return "You are mixing";
  if (status === "mixing") return "Mixing now";
  if (status === "fetching") return "Getting the next song ready";
  if (status === "unavailable") return "No mix for this one";
  if (status === "idle") return "Nothing up next";
  if (status === "ready" && elapsed !== null) return `Next mix in ${countdown(-elapsed)}`;
  return "Listening ahead";
}
