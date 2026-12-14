import type { HistoryItem } from "./api-types";

export type HistoryRow =
  | { type: "header"; key: string; label: string }
  | { type: "item"; key: string; item: HistoryItem };

function startOfDay(ms: number): number {
  const date = new Date(ms);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

export function dayKey(ms: number): string {
  const date = new Date(ms);
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
}

export function dayLabel(ms: number, now = Date.now()): string {
  const difference = Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);
  if (difference === 0) return "Today";
  if (difference === 1) return "Yesterday";
  const date = new Date(ms);
  const sameYear = date.getFullYear() === new Date(now).getFullYear();
  return date.toLocaleDateString(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

export function groupHistory(items: readonly HistoryItem[], now = Date.now()): HistoryRow[] {
  const rows: HistoryRow[] = [];
  let currentDay: string | null = null;
  for (const item of items) {
    const key = dayKey(item.startedAt);
    if (key !== currentDay) {
      currentDay = key;
      rows.push({
        type: "header",
        key: `day:${key}`,
        label: dayLabel(item.startedAt, now),
      });
    }
    rows.push({ type: "item", key: item.id, item });
  }
  return rows;
}
