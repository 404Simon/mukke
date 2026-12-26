import type { components } from "../../api/schema";
import type { Id } from "../types";

export type Profile = components["schemas"]["Profile"];
export type Jump = components["schemas"]["Jump"];

export const STYLES = [
  "blend",
  "sweep",
  "swap",
  "tease",
  "loop",
  "echo",
  "roll",
  "brake",
  "wash",
  "cut",
  "double",
  "chop",
] as const;

export type Style = (typeof STYLES)[number];
export type Length = "short" | "normal" | "long";
export type Play = "highlights" | "most";
export type Harmony = "same" | "close" | "unknown" | "clash";
export type Reason =
  | "tempoFits"
  | "keysFit"
  | "singingDone"
  | "dropSwap"
  | "dropOver"
  | "landsOnDrop"
  | "newSection"
  | "energyRises"
  | "energyFalls"
  | "endsAbruptly"
  | "quietMoment";

export const KNOBS = ["level", "low", "mid", "high", "filter", "echo", "reverb"] as const;

export type Knob = (typeof KNOBS)[number];
export type Side = "from" | "to";
export type Point = readonly [time: number, value: number];

export interface Look {
  style: Style;
  entrance: "airy" | "muffled" | "thin" | "full";
  exit: "echo" | "thin" | "sink" | "fade";
}

export interface Move {
  deck: Side;
  control: Knob | "riser";
  points: Point[];
}

export interface TransitionRequest {
  from: Profile;
  to: Profile;
  position: number;
  since: number;
  fromSung: number[];
  toSung: number[];
  now: boolean;
  style: Style | null;
  length: Length;
  play: Play;
  recent: Look[];
}

export interface Transition {
  look: Look;
  available: Style[];
  reasons: Reason[];
  harmony: Harmony;
  beatMatched: boolean;
  start: number;
  length: number;
  handover: number;
  tail: number;
  beat: number;
  entry: number;
  entersAfter: number;
  rate: number;
  glide: number;
  fromJumps: Jump[];
  toJumps: Jump[];
  brakeAfter: number | null;
  stretch: Jump | null;
  moves: Move[];
}

export type DjStatus = "off" | "idle" | "preparing" | "ready" | "fetching" | "mixing" | "unavailable";

export interface DjState {
  enabled: boolean;
  status: DjStatus;
  from: Id | null;
  to: Id | null;
  transition: Transition | null;
  style: Style | null;
  length: Length;
  play: Play;
  held: boolean;
  extendable: boolean;
}

export type DjChoice = Pick<DjState, "style" | "length" | "play">;

export type Knobs = Record<Knob, number>;

export interface DeckReading {
  position: number;
  knobs: Knobs;
}

export interface DjReading {
  elapsed: number | null;
  from: DeckReading | null;
  to: DeckReading | null;
}

export interface DjControls {
  setEnabled(on: boolean): void;
  mixNow(): void;
  keepGoing(): boolean;
  choose(choice: Partial<DjChoice>): void;
  turn(side: Side, knob: Knob, value: number): void;
  crossfade(position: number): void;
  release(): void;
  read(): DjReading;
}

export const DJ_OFF: DjState = {
  enabled: false,
  status: "off",
  from: null,
  to: null,
  transition: null,
  style: null,
  length: "normal",
  play: "highlights",
  held: false,
  extendable: false,
};
