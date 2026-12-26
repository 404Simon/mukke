import { expect, test } from "vitest";
import { DJ_OFF } from "../../audio/dj/types";
import type { PlayerState } from "../../audio";
import { lastTrackOf } from "./autoplay";

function state(patch: Partial<PlayerState>): PlayerState {
  return {
    queue: { items: [{ id: "1", trackId: "a" }, { id: "2", trackId: "b" }], index: 1, contextLabel: null },
    trackId: "b",
    playing: true,
    buffering: false,
    volume: 1,
    shuffle: false,
    repeat: "off",
    eternal: { enabled: false, status: "off" },
    dj: DJ_OFF,
    error: null,
    ...patch,
  };
}

test("autoplay asks for more only while the last song plays", () => {
  expect(lastTrackOf(state({}))).toBe("b");
  expect(lastTrackOf(state({ queue: { ...state({}).queue, index: 0 }, trackId: "a" }))).toBeNull();
  expect(lastTrackOf(state({ playing: false }))).toBeNull();
  expect(lastTrackOf(state({ repeat: "all" }))).toBeNull();
  expect(lastTrackOf(state({ eternal: { enabled: true, status: "ready" } }))).toBeNull();
  expect(lastTrackOf(state({ queue: { items: [], index: 0, contextLabel: null }, trackId: null }))).toBeNull();
});
