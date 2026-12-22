import { describe, expect, test } from "vitest";
import {
  buildQueueRows,
  findActiveLine,
  formatTime,
  queueIndexAt,
} from "./player-utils";
import { dropIndex, dropOffset } from "../../ui/sortable";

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

describe("queueIndexAt", () => {
  const items = ["a", "b", "c", "d"].map((id) => ({ id, trackId: id }));
  const rows = buildQueueRows(items, 1);

  test("rows are upcoming songs first, then the ones before", () => {
    expect(rows.map((row) => row.key)).toEqual(["header:next", "item:c", "item:d", "header:rest", "item:a"]);
  });

  test("a drop lands next to its visible neighbour", () => {
    expect(queueIndexAt(rows, 1, 2)).toBe(3);
    expect(queueIndexAt(rows, 2, 1)).toBe(2);
    expect(queueIndexAt(rows, 4, 1)).toBe(1);
    expect(queueIndexAt(rows, 4, 2)).toBe(2);
    expect(queueIndexAt(rows, 2, 4)).toBe(1);
  });
});

describe("dropping a sorted row", () => {
  const slots = [
    { start: 0, size: 40 },
    { start: 40, size: 60 },
    { start: 100, size: 60 },
    { start: 160, size: 60 },
  ];
  const slot = (index: number) => slots[index] ?? { start: 0, size: 0 };

  test("a row takes the place of the one it passes the middle of", () => {
    expect(dropIndex(1, 0, 4, 1, slot)).toBe(1);
    expect(dropIndex(1, 59, 4, 1, slot)).toBe(1);
    expect(dropIndex(1, 61, 4, 1, slot)).toBe(2);
    expect(dropIndex(1, 900, 4, 1, slot)).toBe(3);
    expect(dropIndex(3, -900, 4, 1, slot)).toBe(1);
  });

  test("a row settles where the others made room", () => {
    expect(dropOffset(1, 3, slot)).toBe(120);
    expect(dropOffset(3, 1, slot)).toBe(-120);
    expect(dropOffset(2, 2, slot)).toBe(0);
  });
});
