import { useEffect, useRef, type ReactNode } from "react";
import { usePageVirtualizer, useRemeasure } from "./page";
import { useSortable, type SortableOptions } from "./sortable";
import { cn } from "./utils";

export interface VirtualListProps<T> {
  items: readonly T[];
  rowHeight: number | ((index: number) => number);
  getKey: (item: T, index: number) => string;
  renderItem: (item: T, index: number, lifted: boolean) => ReactNode;
  sortable?: Pick<SortableOptions, "onDrop" | "onHold">;
  className?: string;
  onEndReached?: () => void;
  testId?: string;
}

const END_THRESHOLD = 8;

export function VirtualList<T>({
  items,
  rowHeight,
  getKey,
  renderItem,
  sortable,
  className,
  onEndReached,
  testId,
}: VirtualListProps<T>) {
  const pinnedRef = useRef<number | null>(null);
  const { containerRef, virtualizer, scrollMargin } = usePageVirtualizer({
    pinnedRef,
    count: items.length,
    estimateSize: typeof rowHeight === "number" ? () => rowHeight : rowHeight,
    getItemKey: (index) => {
      const item = items[index];
      return item === undefined ? index : getKey(item, index);
    },
  });
  useRemeasure(virtualizer, items, rowHeight);
  const { drag, listProps, rowStyle } = useSortable(containerRef, {
    count: items.length,
    slot: (index) => virtualizer.measurementsCache[index] ?? { start: 0, size: 0 },
    onDrop: () => undefined,
    ...sortable,
  });
  pinnedRef.current = drag?.from ?? null;
  const rows = virtualizer.getVirtualItems();
  const lastIndex = rows.at(-1)?.index ?? -1;

  useEffect(() => {
    if (items.length > 0 && lastIndex >= items.length - END_THRESHOLD) onEndReached?.();
  }, [items.length, lastIndex, onEndReached]);

  return (
    <div
      ref={containerRef}
      {...(sortable !== undefined && listProps)}
      data-testid={testId}
      className={cn("relative", className)}
      style={{ height: virtualizer.getTotalSize() }}
    >
      {rows.map((row) => {
        const item = items[row.index];
        if (item === undefined) return null;
        return (
          <div
            key={row.key}
            className="absolute inset-x-0 top-0"
            data-sort-index={sortable === undefined ? undefined : row.index}
            style={{ height: row.size, ...rowStyle(row.index, row.start - scrollMargin) }}
          >
            {renderItem(item, row.index, drag?.from === row.index && !drag.settling)}
          </div>
        );
      })}
    </div>
  );
}
