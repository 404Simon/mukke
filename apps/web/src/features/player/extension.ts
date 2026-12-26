import {
  AudioLines,
  Disc3,
  FastForward,
  Infinity as InfinityIcon,
  ListMusic,
  Maximize2,
  MicVocal,
  Play,
  Repeat,
  Rewind,
  Shuffle,
  SkipBack,
  SkipForward,
  X,
  Zap,
} from "lucide-react";
import { createElement, lazy, Suspense } from "react";
import { player } from "../../audio";
import type { Command, Extension, KeyBinding } from "../../shell/extension";
import { useShellUi } from "../../shell/ui-state";
import { openNowPlayingView } from "./navigation";
import { useSimilarityAvailable } from "../library/similar";
import { DjTab, EternalTab, LyricsTab, QueueTab, SimilarTab } from "./panels";

const PlayerBar = lazy(() => import("./PlayerBar"));
const PlayerHost = lazy(() => import("./PlayerHost"));

function PlayerBarSlot() {
  return createElement(Suspense, { fallback: null }, createElement(PlayerBar));
}

function PlayerHostSlot() {
  return createElement(Suspense, { fallback: null }, createElement(PlayerHost));
}

const NEXT_REPEAT = { off: "all", all: "one", one: "off" } as const;

function seekBy(deltaMs: number): void {
  const { positionMs, durationMs } = player.position();
  if (durationMs <= 0) return;
  player.seek(Math.max(0, Math.min(durationMs, positionMs + deltaMs)));
}

function clearQueue(): void {
  const { items } = player.getState().queue;
  if (items.length > 0) player.removeFromQueue(items.map((item) => item.id));
}

function removeCurrent(): void {
  const { items, index } = player.getState().queue;
  const item = items[index];
  if (item !== undefined) player.removeFromQueue([item.id]);
}

function moveCurrent(direction: -1 | 1): void {
  const { items, index } = player.getState().queue;
  const item = items[index];
  if (item === undefined) return;
  const target = Math.max(0, Math.min(items.length - 1, index + direction));
  if (target !== index) player.moveQueueItem(item.id, target);
}

const commands: Command[] = [
  {
    id: "player.toggle",
    title: "Play or pause",
    section: "Player",
    keywords: ["pause", "resume", "transport"],
    icon: Play,
    shortcut: "p",
    run: () => player.toggle(),
  },
  {
    id: "player.next",
    title: "Next track",
    section: "Player",
    keywords: ["skip", "forward"],
    icon: SkipForward,
    shortcut: ">",
    run: () => player.next(),
  },
  {
    id: "player.previous",
    title: "Previous track",
    section: "Player",
    keywords: ["skip", "back"],
    icon: SkipBack,
    shortcut: "<",
    run: () => player.previous(),
  },
  {
    id: "player.seek-forward",
    title: "Seek forward 5 seconds",
    section: "Player",
    keywords: ["skip", "jump"],
    icon: FastForward,
    shortcut: "f",
    run: () => seekBy(5000),
  },
  {
    id: "player.seek-back",
    title: "Seek back 5 seconds",
    section: "Player",
    keywords: ["rewind", "jump"],
    icon: Rewind,
    shortcut: "b",
    run: () => seekBy(-5000),
  },
  {
    id: "player.toggle-shuffle",
    title: "Toggle shuffle",
    section: "Player",
    keywords: ["random", "mix"],
    icon: Shuffle,
    shortcut: "x",
    run: () => player.setShuffle(!player.getState().shuffle),
  },
  {
    id: "player.cycle-repeat",
    title: "Cycle repeat mode",
    section: "Player",
    keywords: ["loop", "off", "all", "one"],
    icon: Repeat,
    shortcut: "z",
    run: () => player.setRepeat(NEXT_REPEAT[player.getState().repeat]),
  },
  {
    id: "player.toggle-eternal",
    title: "Toggle eternal mode",
    section: "Player",
    keywords: ["endless", "infinite", "loop"],
    icon: InfinityIcon,
    shortcut: "e",
    run: () => player.setEternal(!player.getState().eternal.enabled),
  },
  {
    id: "player.toggle-dj",
    title: "Toggle auto DJ",
    section: "Player",
    keywords: ["mix", "transitions", "crossfade"],
    icon: Disc3,
    shortcut: "m",
    run: () => player.dj.setEnabled(!player.getState().dj.enabled),
  },
  {
    id: "player.mix-now",
    title: "Mix into the next song now",
    section: "Player",
    keywords: ["auto dj", "transition"],
    icon: Zap,
    run: () => player.dj.mixNow(),
  },
  {
    id: "player.open-dj",
    title: "Open auto DJ",
    section: "Player",
    keywords: ["mix", "crossfader", "effects"],
    icon: Disc3,
    run: () => useShellUi.getState().openRightPanel("dj"),
  },
  {
    id: "player.open-full",
    title: "Open full player",
    section: "Player",
    keywords: ["now playing", "cover", "artwork"],
    icon: Maximize2,
    run: () => openNowPlayingView(),
  },
  {
    id: "player.open-queue",
    title: "Open queue",
    section: "Player",
    keywords: ["up next", "panel"],
    icon: ListMusic,
    run: () => useShellUi.getState().openRightPanel("queue"),
  },
  {
    id: "player.open-lyrics",
    title: "Open lyrics",
    section: "Player",
    keywords: ["words", "text"],
    icon: MicVocal,
    run: () => useShellUi.getState().openRightPanel("lyrics"),
  },
  {
    id: "player.open-eternal",
    title: "Open beat map",
    section: "Player",
    keywords: ["eternal", "branches"],
    icon: AudioLines,
    run: () => useShellUi.getState().openRightPanel("eternal"),
  },
  {
    id: "player.remove-current",
    title: "Remove current track from queue",
    section: "Player",
    keywords: ["queue", "delete"],
    icon: X,
    run: removeCurrent,
  },
  {
    id: "player.move-up",
    title: "Move current track up in queue",
    section: "Player",
    keywords: ["queue", "reorder"],
    icon: ListMusic,
    run: () => moveCurrent(-1),
  },
  {
    id: "player.move-down",
    title: "Move current track down in queue",
    section: "Player",
    keywords: ["queue", "reorder"],
    icon: ListMusic,
    run: () => moveCurrent(1),
  },
  {
    id: "player.clear-queue",
    title: "Clear queue",
    section: "Player",
    keywords: ["empty", "remove all"],
    icon: X,
    run: clearQueue,
  },
];

const keybindings: KeyBinding[] = [
  { id: "player.play-pause", keys: "p", scope: "player", command: "player.toggle" },
  { id: "player.next", keys: ">", scope: "player", command: "player.next" },
  { id: "player.previous", keys: "<", scope: "player", command: "player.previous" },
  { id: "player.seek-forward", keys: "f", scope: "player", command: "player.seek-forward" },
  { id: "player.seek-back", keys: "b", scope: "player", command: "player.seek-back" },
  { id: "player.shuffle", keys: "x", scope: "player", command: "player.toggle-shuffle" },
  { id: "player.repeat", keys: "z", scope: "player", command: "player.cycle-repeat" },
  { id: "player.eternal", keys: "e", scope: "player", command: "player.toggle-eternal" },
  { id: "player.dj", keys: "m", scope: "player", command: "player.toggle-dj" },
];

const extension: Extension = {
  playerBar: PlayerBarSlot,
  hosts: PlayerHostSlot,
  rightPanel: [
    { name: "queue", title: "Queue", component: QueueTab },
    { name: "lyrics", title: "Lyrics", component: LyricsTab },
    { name: "dj", title: "Auto DJ", component: DjTab },
    { name: "similar", title: "Similar", component: SimilarTab, useVisible: useSimilarityAvailable },
    { name: "eternal", title: "Beat map", component: EternalTab },
  ],
  commands,
  keybindings,
};

export default extension;
