import { Disc3, House, LibraryBig, ListMusic, ListPlus, MicVocal, Music2, Play, Search, User } from "lucide-react";
import { Suspense, createElement, lazy } from "react";
import { isTypingTarget, type Extension, type KeyBinding } from "../../shell/registry";
import { moveListFocus, runListCommand } from "./list-control";

const LibraryCommandHost = lazy(() =>
  import("./LibraryCommandHost").then((module) => ({
    default: module.LibraryCommandHost,
  })),
);

function LibraryCommandHostSlot() {
  return createElement(Suspense, { fallback: null }, createElement(LibraryCommandHost));
}

function listKeyBlocked(event: KeyboardEvent): boolean {
  if (event.defaultPrevented || isTypingTarget(event.target)) return true;
  const target = event.target;
  if (target instanceof Element && target.closest('[role="menu"], [role="dialog"], [role="listbox"]') !== null) {
    return true;
  }
  return false;
}

function isInteractiveTarget(target: EventTarget | null): boolean {
  if (target === null || typeof target !== "object") return false;
  const element = target as Partial<HTMLElement>;
  if (typeof element.closest !== "function") return false;
  return element.closest("a, button, input, textarea, select, [contenteditable='true']") !== null;
}

const keybindings: KeyBinding[] = [
  {
    id: "library.list-next",
    keys: ["j", "ArrowDown"],
    scope: "list",
    description: "Next track",
    handler: (event) => {
      if (listKeyBlocked(event)) return false;
      return moveListFocus(1);
    },
  },
  {
    id: "library.list-previous",
    keys: ["k", "ArrowUp"],
    scope: "list",
    description: "Previous track",
    handler: (event) => {
      if (listKeyBlocked(event)) return false;
      return moveListFocus(-1);
    },
  },
  {
    id: "library.list-play",
    keys: "Enter",
    scope: "list",
    description: "Play focused track",
    handler: (event) => {
      if (listKeyBlocked(event) || isInteractiveTarget(event.target)) return false;
      return runListCommand("play");
    },
  },
  {
    id: "library.list-queue",
    keys: "a",
    scope: "list",
    description: "Add focused track to queue",
    handler: (event) => {
      if (listKeyBlocked(event)) return false;
      return runListCommand("add-queue");
    },
  },
];

const extension: Extension = {
  nav: [
    { id: "home", label: "Home", to: "/", icon: House, order: 0, group: "main" },
    { id: "search", label: "Search", to: "/search", icon: Search, order: 10, group: "main", phoneOnly: true },
    { id: "library", label: "Library", to: "/library", icon: LibraryBig, order: 20, group: "main", phoneOnly: true },
    { id: "albums", label: "Albums", to: "/albums", icon: Disc3, order: 0, group: "library" },
    { id: "artists", label: "Artists", to: "/artists", icon: MicVocal, order: 10, group: "library" },
    { id: "tracks", label: "Tracks", to: "/tracks", icon: Music2, order: 20, group: "library" },
  ],
  commands: [
    {
      id: "library.play",
      title: "Play selection",
      section: "Playback",
      keywords: ["play", "track", "selected", "focused"],
      icon: Play,
      run: () => {
        runListCommand("play");
      },
    },
    {
      id: "library.play-next",
      title: "Play selection next",
      section: "Playback",
      keywords: ["play next", "queue", "selected", "track"],
      icon: ListPlus,
      run: () => {
        runListCommand("play-next");
      },
    },
    {
      id: "library.add-queue",
      title: "Add selection to queue",
      section: "Playback",
      keywords: ["queue", "enqueue", "selected", "track"],
      icon: ListMusic,
      run: () => {
        runListCommand("add-queue");
      },
    },
    {
      id: "library.go-album",
      title: "Go to album",
      section: "Navigation",
      keywords: ["album", "track", "open"],
      icon: Music2,
      run: () => {
        runListCommand("go-album");
      },
    },
    {
      id: "library.go-artist",
      title: "Go to artist",
      section: "Navigation",
      keywords: ["artist", "track", "open"],
      icon: User,
      run: () => {
        runListCommand("go-artist");
      },
    },
  ],
  keybindings,
  hosts: LibraryCommandHostSlot,
};

export default extension;
