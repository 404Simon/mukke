import { expect, test } from "vitest";
import { DJ_OFF } from "./dj/types";
import { stillDj } from "./fixtures/dj";
import { player, setController } from "./player";
import type { PlayerController, PlayerState } from "./types";

function fakeController(calls: string[]): PlayerController {
  const state: PlayerState = {
    queue: { items: [], index: 0, contextLabel: null },
    trackId: null,
    playing: false,
    buffering: false,
    volume: 1,
    shuffle: false,
    repeat: "off",
    eternal: { enabled: false, status: "off" },
    dj: DJ_OFF,
    error: null,
  };
  const record = (name: string) => (..._args: unknown[]) => {
    calls.push(name);
  };
  return {
    dj: stillDj,
    getState: () => state,
    subscribe: () => () => undefined,
    position: () => ({ positionMs: 0, durationMs: 0 }),
    playQueue: record("playQueue"),
    enqueue: record("enqueue"),
    removeFromQueue: record("removeFromQueue"),
    moveQueueItem: record("moveQueueItem"),
    jump: record("jump"),
    play: record("play"),
    pause: record("pause"),
    toggle: record("toggle"),
    next: record("next"),
    previous: record("previous"),
    seek: record("seek"),
    setVolume: record("setVolume"),
    setShuffle: record("setShuffle"),
    setRepeat: record("setRepeat"),
    setEternal: record("setEternal"),
    setReplayGain: record("setReplayGain"),
    setCrossfade: record("setCrossfade"),
    setEternalOptions: record("setEternalOptions"),
  };
}

test("player delegates to the active controller and swaps behind the same object", () => {
  const firstCalls: string[] = [];
  const secondCalls: string[] = [];
  const first = fakeController(firstCalls);
  const second = fakeController(secondCalls);
  setController(first);
  expect(firstCalls).toEqual(["setReplayGain", "setCrossfade", "setEternalOptions"]);
  firstCalls.length = 0;
  expect(player.getState()).toBe(first.getState());
  player.playQueue(["a"], 0);
  expect(firstCalls).toEqual(["playQueue"]);
  setController(second);
  expect(secondCalls).toEqual(["setReplayGain", "setCrossfade", "setEternalOptions"]);
  secondCalls.length = 0;
  expect(player.getState()).toBe(second.getState());
  player.pause();
  player.setEternal(true);
  player.setReplayGain("off");
  player.setCrossfade(3);
  player.setEternalOptions({ threshold: 0.2 });
  expect(secondCalls).toEqual([
    "pause",
    "setEternal",
    "setReplayGain",
    "setCrossfade",
    "setEternalOptions",
  ]);
  expect(firstCalls).toEqual(["playQueue"]);
});
