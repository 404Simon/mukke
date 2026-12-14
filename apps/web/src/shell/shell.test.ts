import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { getDeviceId, getDeviceName, setDeviceName, detectDeviceName, uuidv7 } from "../data/ws";
import { loadExtensions } from "./extension";
import {
  activateScope,
  activeScopes,
  bindingLabel,
  dispatchKeyBinding,
  isTypingTarget,
  matchesBinding,
  useRegistry,
  type Command,
  type KeyBinding,
} from "./registry";
import { initTheme, useTheme } from "./theme";

function keyEvent(init: KeyboardEventInit, target?: HTMLElement): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  if (target !== undefined) target.dispatchEvent(event);
  return event;
}

function resetRegistry() {
  useRegistry.setState({
    nav: [],
    commands: [],
    keybindings: [],
    playerBar: [],
    miniPlayer: [],
    rightPanels: [],
    topbarRight: [],
    sidebar: [],
  });
}

describe("keybinding registry", () => {
  beforeEach(() => {
    resetRegistry();
  });

  test("matches ctrl and cmd combinations and shifted characters", () => {
    expect(matchesBinding(keyEvent({ key: "k", ctrlKey: true }), ["Ctrl+K", "Cmd+K"])).toBe(true);
    expect(matchesBinding(keyEvent({ key: "k", metaKey: true }), ["Ctrl+K", "Cmd+K"])).toBe(true);
    expect(matchesBinding(keyEvent({ key: "k" }), ["Ctrl+K"])).toBe(false);
    expect(matchesBinding(keyEvent({ key: "?", shiftKey: true }), "?")).toBe(true);
    expect(matchesBinding(keyEvent({ key: "P", shiftKey: true }), "p")).toBe(false);
    expect(matchesBinding(keyEvent({ key: "p" }), "p")).toBe(true);
  });

  test("ignores keys while typing in inputs and contenteditable elements", () => {
    const input = document.createElement("input");
    const editable = document.createElement("div");
    editable.setAttribute("contenteditable", "true");
    document.body.append(input, editable);
    let runs = 0;
    const binding: KeyBinding = {
      keys: "p",
      description: "Play",
      handler: () => {
        runs += 1;
      },
    };
    useRegistry.getState().registerKeybinding(binding);
    expect(isTypingTarget(input)).toBe(true);
    expect(isTypingTarget(editable)).toBe(true);
    expect(dispatchKeyBinding(keyEvent({ key: "p" }, input))).toBe(false);
    expect(dispatchKeyBinding(keyEvent({ key: "p" }, editable))).toBe(false);
    expect(runs).toBe(0);
    expect(dispatchKeyBinding(keyEvent({ key: "p" }))).toBe(true);
    expect(runs).toBe(1);
    input.remove();
    editable.remove();
  });

  test("honors scopes and runs commands", () => {
    let ran = 0;
    const command: Command = {
      id: "test.play",
      title: "Play",
      run: () => {
        ran += 1;
      },
    };
    useRegistry.getState().registerCommand(command);
    useRegistry.getState().registerKeybinding({
      keys: "j",
      scope: "list",
      description: "Next row",
      command: "test.play",
    });
    expect(dispatchKeyBinding(keyEvent({ key: "j" }))).toBe(false);
    const release = activateScope("list");
    expect(activeScopes().has("list")).toBe(true);
    expect(dispatchKeyBinding(keyEvent({ key: "j" }))).toBe(true);
    expect(ran).toBe(1);
    release();
    expect(dispatchKeyBinding(keyEvent({ key: "j" }))).toBe(false);
    expect(bindingLabel({ keys: ["Ctrl+K", "Cmd+K"], description: "Palette" })).toBe(
      "Ctrl+K / Cmd+K",
    );
  });

  test("loads extensions with single or array slots", () => {
    const Component = () => null;
    const extension = {
      nav: [{ id: "x", label: "X", to: "/x" }],
      commands: [{ id: "x.cmd", title: "X", run: () => undefined }],
      keybindings: [{ keys: "p", description: "Play" }],
      playerBar: Component,
      miniPlayer: [Component],
      rightPanel: [{ name: "queue", component: Component }],
      topbarRight: [Component],
      sidebar: Component,
    };
    useRegistry.getState().registerExtension(extension);
    const state = useRegistry.getState();
    expect(state.nav.map((item) => item.id)).toContain("x");
    expect(state.commands.map((item) => item.id)).toContain("x.cmd");
    expect(state.keybindings.map((item) => item.keys)).toContain("p");
    expect(state.playerBar).toEqual([Component]);
    expect(state.miniPlayer).toEqual([Component]);
    expect(state.rightPanels[0]?.name).toBe("queue");
    expect(state.topbarRight).toEqual([Component]);
    expect(state.sidebar).toEqual([Component]);
    resetRegistry();
    loadExtensions();
    loadExtensions();
  });
});

describe("theme", () => {
  afterEach(() => {
    localStorage.clear();
    document.documentElement.classList.remove("dark");
  });

  test("stores the chosen mode and toggles the dark class", () => {
    const original = window.matchMedia;
    window.matchMedia = ((query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      addListener: () => undefined,
      removeListener: () => undefined,
      dispatchEvent: () => false,
    })) as unknown as typeof window.matchMedia;
    initTheme();
    useTheme.getState().setMode("dark");
    expect(localStorage.getItem("mukke-theme")).toBe("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    useTheme.getState().setMode("light");
    expect(localStorage.getItem("mukke-theme")).toBe("light");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    useTheme.getState().setMode("system");
    expect(localStorage.getItem("mukke-theme")).toBe("system");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    window.matchMedia = original;
  });
});

describe("device identity", () => {
  afterEach(() => {
    localStorage.clear();
  });

  test("creates a stable UUIDv7 device id", () => {
    const id = getDeviceId();
    expect(id).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/,
    );
    expect(getDeviceId()).toBe(id);
    expect(uuidv7()).not.toBe(uuidv7());
  });

  test("defaults device name to browser and OS and stores overrides", () => {
    const descriptor = Object.getOwnPropertyDescriptor(navigator, "userAgent");
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value:
        "Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0",
    });
    expect(detectDeviceName()).toBe("Firefox on Linux");
    expect(getDeviceName()).toBe("Firefox on Linux");
    setDeviceName("Living room");
    expect(getDeviceName()).toBe("Living room");
    setDeviceName("");
    expect(getDeviceName()).toBe("Firefox on Linux");
    if (descriptor !== undefined) Object.defineProperty(navigator, "userAgent", descriptor);
  });
});
