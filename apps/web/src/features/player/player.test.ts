import { describe, expect, test } from "vitest";
import {
  buildQueueDropLayout,
  buildQueueRows,
  findActiveLine,
  findDropTarget,
  findFullscreenDropTarget,
  formatTime,
  moveTargetIndex,
  type DropTarget,
} from "./player-utils";

describe("formatTime", () => {
  test("formats minutes and seconds", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(65_999)).toBe("1:05");
    expect(formatTime(-500)).toBe("0:00");
  });

  test("formats hours", () => {
    expect(formatTime(3_661_000)).toBe("1:01:01");
  });
});

describe("findActiveLine", () => {
  const lines = [
    { timeMs: 1000, text: "one" },
    { timeMs: 2500, text: "two" },
    { timeMs: 4000, text: "three" },
  ];

  test("returns -1 before the first timestamp", () => {
    expect(findActiveLine(lines, 0)).toBe(-1);
    expect(findActiveLine(lines, 999)).toBe(-1);
  });

  test("selects the latest line at or before the position", () => {
    expect(findActiveLine(lines, 1000)).toBe(0);
    expect(findActiveLine(lines, 2499)).toBe(0);
    expect(findActiveLine(lines, 2500)).toBe(1);
    expect(findActiveLine(lines, 99_000)).toBe(2);
  });

  test("skips lines without timestamps", () => {
    expect(findActiveLine([{ text: "plain" }, ...lines], 3000)).toBe(2);
  });

  test("starts from the last index forward and backward", () => {
    expect(findActiveLine(lines, 2600, 0)).toBe(1);
    expect(findActiveLine(lines, 2600, 2)).toBe(1);
    expect(findActiveLine(lines, 500, 2)).toBe(-1);
    expect(findActiveLine(lines, 99_000, 1)).toBe(2);
    expect(findActiveLine(lines, 1500, 99)).toBe(0);
  });
});

describe("moveTargetIndex", () => {
  test("moving forward accounts for removing the source first", () => {
    expect(moveTargetIndex(0, 2, "after")).toBe(2);
    expect(moveTargetIndex(0, 2, "before")).toBe(1);
  });

  test("moving backward shifts after the target", () => {
    expect(moveTargetIndex(2, 0, "before")).toBe(0);
    expect(moveTargetIndex(2, 0, "after")).toBe(1);
  });

  test("dropping near the source stays in place", () => {
    expect(moveTargetIndex(1, 2, "before")).toBe(1);
    expect(moveTargetIndex(2, 1, "after")).toBe(2);
  });
});

describe("buildQueueRows", () => {
  const items = [
    { id: "a", trackId: "t-a" },
    { id: "b", trackId: "t-b" },
    { id: "c", trackId: "t-c" },
  ];

  test("lists upcoming tracks under Next up and earlier tracks under Rest", () => {
    const rows = buildQueueRows(items, 1);
    expect(rows.map((row) => (row.type === "header" ? `#${row.label}` : row.item.id))).toEqual([
      "#Next up",
      "c",
      "#Rest",
      "a",
    ]);
    const itemRow = rows[1];
    expect(itemRow?.type === "item" ? itemRow.queueIndex : -1).toBe(2);
  });

  test("returns an empty list for an empty queue", () => {
    expect(buildQueueRows([], 0)).toEqual([]);
  });

  test("shows all tracks when there is no current index", () => {
    const rows = buildQueueRows(items, -1);
    expect(rows.map((row) => (row.type === "header" ? `#${row.label}` : row.item.id))).toEqual([
      "#Next up",
      "a",
      "b",
      "c",
    ]);
  });
});

describe("findDropTarget", () => {
  const rows = buildQueueRows(
    [
      { id: "a", trackId: "t-a" },
      { id: "b", trackId: "t-b" },
      { id: "c", trackId: "t-c" },
    ],
    1,
  );
  const layout = buildQueueDropLayout(rows, 28, 56);
  const target: DropTarget = { queueIndex: -1, edge: "before" };

  test("maps headers to the next item and items to their half edge", () => {
    expect(findDropTarget(layout, 5, target)).toEqual({ queueIndex: 2, edge: "before" });
    expect(findDropTarget(layout, 28, target)).toEqual({ queueIndex: 2, edge: "before" });
    expect(findDropTarget(layout, 55, target)).toEqual({ queueIndex: 2, edge: "before" });
    expect(findDropTarget(layout, 56, target)).toEqual({ queueIndex: 2, edge: "after" });
    expect(findDropTarget(layout, 84, target)).toEqual({ queueIndex: 0, edge: "before" });
    expect(findDropTarget(layout, 112, target)).toEqual({ queueIndex: 0, edge: "before" });
    expect(findDropTarget(layout, 140, target)).toEqual({ queueIndex: 0, edge: "after" });
  });

  test("falls before the first item above the list and after the last below it", () => {
    expect(findDropTarget(layout, -1, target)).toEqual({ queueIndex: 2, edge: "before" });
    expect(findDropTarget(layout, layout.total, target)).toEqual({
      queueIndex: 0,
      edge: "after",
    });
  });

  test("returns null when there are no item rows", () => {
    const empty = buildQueueDropLayout(
      [{ type: "header", key: "header:next", label: "Next up" }],
      28,
      56,
    );
    expect(findDropTarget(empty, 10, target)).toBeNull();
  });
});

describe("findFullscreenDropTarget", () => {
  const target: DropTarget = { queueIndex: -1, edge: "before" };

  test("uses direct index math for equal-height rows", () => {
    expect(findFullscreenDropTarget(3, 0, 56, target)).toEqual({ queueIndex: 0, edge: "before" });
    expect(findFullscreenDropTarget(3, 27, 56, target)).toEqual({
      queueIndex: 0,
      edge: "before",
    });
    expect(findFullscreenDropTarget(3, 28, 56, target)).toEqual({
      queueIndex: 0,
      edge: "after",
    });
    expect(findFullscreenDropTarget(3, 56, 56, target)).toEqual({
      queueIndex: 1,
      edge: "before",
    });
    expect(findFullscreenDropTarget(3, 167, 56, target)).toEqual({
      queueIndex: 2,
      edge: "after",
    });
  });

  test("falls before the first item above the list and after the last below it", () => {
    expect(findFullscreenDropTarget(3, -1, 56, target)).toEqual({
      queueIndex: 0,
      edge: "before",
    });
    expect(findFullscreenDropTarget(3, 168, 56, target)).toEqual({
      queueIndex: 2,
      edge: "after",
    });
    expect(findFullscreenDropTarget(0, 0, 56, target)).toBeNull();
  });
});
