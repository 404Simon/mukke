import type { ComponentType } from "react";
import { create } from "zustand";

export type KeyScope = "global" | "list" | "player" | "dialog";

export interface Command {
  id: string;
  title: string;
  section?: string;
  keywords?: string[];
  shortcut?: string;
  icon?: ComponentType<{ className?: string }>;
  // Shown for any non-empty palette query, which run receives.
  withQuery?: boolean;
  run: (query?: string) => void | Promise<void>;
}

export interface KeyBinding {
  id?: string;
  keys: string | string[];
  scope?: KeyScope;
  description?: string;
  command?: string;
  handler?: (event: KeyboardEvent) => void | boolean;
}

export interface NavItem {
  id: string;
  label: string;
  to: string;
  icon?: ComponentType<{ className?: string }>;
  order?: number;
}

export interface RightPanelTab {
  name: string;
  title?: string;
  component: ComponentType;
}

export interface Extension {
  nav?: NavItem[];
  commands?: Command[];
  keybindings?: KeyBinding[];
  playerBar?: ComponentType | ComponentType[];
  miniPlayer?: ComponentType | ComponentType[];
  rightPanel?: RightPanelTab | RightPanelTab[];
  topbarRight?: ComponentType | ComponentType[];
  sidebar?: ComponentType | ComponentType[];
}

interface RegistryState {
  nav: NavItem[];
  commands: Command[];
  keybindings: KeyBinding[];
  playerBar: ComponentType[];
  miniPlayer: ComponentType[];
  rightPanels: RightPanelTab[];
  topbarRight: ComponentType[];
  sidebar: ComponentType[];
  registerExtension: (extension: Extension) => void;
  registerCommand: (command: Command) => () => void;
  registerKeybinding: (binding: KeyBinding) => () => void;
}

function asArray<T>(value: T | T[] | undefined): T[] {
  if (value === undefined) return [];
  return Array.isArray(value) ? value : [value];
}

export const useRegistry = create<RegistryState>((set) => ({
  nav: [],
  commands: [],
  keybindings: [],
  playerBar: [],
  miniPlayer: [],
  rightPanels: [],
  topbarRight: [],
  sidebar: [],
  registerExtension: (extension) => {
    set((state) => ({
      nav: [...state.nav, ...asArray(extension.nav)],
      commands: [...state.commands, ...asArray(extension.commands)],
      keybindings: [...state.keybindings, ...asArray(extension.keybindings)],
      playerBar: [...state.playerBar, ...asArray(extension.playerBar)],
      miniPlayer: [...state.miniPlayer, ...asArray(extension.miniPlayer)],
      rightPanels: [...state.rightPanels, ...asArray(extension.rightPanel)],
      topbarRight: [...state.topbarRight, ...asArray(extension.topbarRight)],
      sidebar: [...state.sidebar, ...asArray(extension.sidebar)],
    }));
  },
  registerCommand: (command) => {
    set((state) => ({ commands: [...state.commands, command] }));
    return () => {
      set((state) => ({ commands: state.commands.filter((item) => item !== command) }));
    };
  },
  registerKeybinding: (binding) => {
    set((state) => ({ keybindings: [...state.keybindings, binding] }));
    return () => {
      set((state) => ({ keybindings: state.keybindings.filter((item) => item !== binding) }));
    };
  },
}));

export function registerKeybinding(binding: KeyBinding): () => void {
  return useRegistry.getState().registerKeybinding(binding);
}

export function registerCommand(command: Command): () => void {
  return useRegistry.getState().registerCommand(command);
}

const activeScopeCounts = new Map<KeyScope, number>();

export function activateScope(scope: KeyScope): () => void {
  activeScopeCounts.set(scope, (activeScopeCounts.get(scope) ?? 0) + 1);
  return () => {
    const next = (activeScopeCounts.get(scope) ?? 1) - 1;
    if (next <= 0) activeScopeCounts.delete(scope);
    else activeScopeCounts.set(scope, next);
  };
}

export function activeScopes(): Set<KeyScope> {
  const result = new Set<KeyScope>(["global"]);
  for (const scope of activeScopeCounts.keys()) result.add(scope);
  return result;
}

export function isTypingTarget(target: EventTarget | null): boolean {
  if (target === null || typeof target !== "object") return false;
  const element = target as Partial<HTMLElement>;
  if (typeof element.tagName === "string") {
    const tag = element.tagName.toLowerCase();
    if (tag === "input" || tag === "textarea" || tag === "select") return true;
  }
  if (element.isContentEditable === true) return true;
  if (typeof element.closest === "function") {
    return element.closest('[contenteditable="true"], [role="textbox"]') !== null;
  }
  return false;
}

interface ParsedBinding {
  key: string;
  ctrl: boolean;
  meta: boolean;
  alt: boolean;
  shift: boolean;
}

function normalizeEventKey(key: string): string {
  if (key === " ") return "space";
  if (key.length === 1) return key.toLowerCase();
  return key.toLowerCase();
}

function parseBinding(combo: string): ParsedBinding {
  const parts = combo.split("+").map((part) => part.trim());
  const keyPart = parts.pop() ?? "";
  const mods = new Set(parts.map((part) => part.toLowerCase()));
  const key = normalizeEventKey(keyPart);
  return {
    key,
    ctrl: mods.has("ctrl") || mods.has("control"),
    meta: mods.has("cmd") || mods.has("meta") || mods.has("command"),
    alt: mods.has("alt") || mods.has("option"),
    shift: mods.has("shift"),
  };
}

function matchesCombo(event: KeyboardEvent, combo: string): boolean {
  const parsed = parseBinding(combo);
  if (event.ctrlKey !== parsed.ctrl) return false;
  if (event.metaKey !== parsed.meta) return false;
  if (event.altKey !== parsed.alt) return false;
  const key = normalizeEventKey(event.key);
  if (key !== parsed.key) return false;
  const isLetter = parsed.key.length === 1 && /\p{L}/u.test(parsed.key);
  if (parsed.shift !== event.shiftKey && (parsed.shift || isLetter)) return false;
  return true;
}

export function matchesBinding(event: KeyboardEvent, keys: string | string[]): boolean {
  const list = Array.isArray(keys) ? keys : [keys];
  return list.some((combo) => matchesCombo(event, combo));
}

export function dispatchKeyBinding(
  event: KeyboardEvent,
  options?: { scopes?: Iterable<KeyScope>; allowTyping?: boolean },
): boolean {
  if (!options?.allowTyping && isTypingTarget(event.target)) return false;
  const scopes = new Set<KeyScope>(["global"]);
  if (options?.scopes !== undefined) {
    for (const scope of options.scopes) scopes.add(scope);
  } else {
    for (const scope of activeScopes()) scopes.add(scope);
  }
  const { keybindings, commands } = useRegistry.getState();
  for (const binding of keybindings) {
    const scope = binding.scope ?? "global";
    if (!scopes.has(scope)) continue;
    if (!matchesBinding(event, binding.keys)) continue;
    const command =
      binding.command === undefined
        ? undefined
        : commands.find((item) => item.id === binding.command);
    if (command === undefined && binding.handler === undefined) continue;
    if (binding.handler !== undefined) {
      const result = binding.handler(event);
      if (result === false) continue;
    }
    if (command !== undefined) void command.run();
    return true;
  }
  return false;
}

export function bindingLabel(binding: KeyBinding): string {
  return Array.isArray(binding.keys) ? binding.keys.join(" / ") : binding.keys;
}
