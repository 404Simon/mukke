import { useEffect, type ReactNode } from "react";
import { usePageVirtualizer, useRemeasure } from "./page";
import { cn } from "./utils";

export interface VirtualListProps<T> {
  items: readonly T[];
  rowHeight: number | ((index: number) => number);
  getKey: (item: T, index: number) => string;
  renderItem: (item: T, index: number) => ReactNode;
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
  className,
  onEndReached,
  testId,
}: VirtualListProps<T>) {
  const { containerRef, virtualizer, scrollMargin } = usePageVirtualizer({
    count: items.length,
    estimateSize: typeof rowHeight === "number" ? () => rowHeight : rowHeight,
    getItemKey: (index) => {
      const item = items[index];
      return item === undefined ? index : getKey(item, index);
    },
  });
  useRemeasure(virtualizer, items, rowHeight);
  const rows = virtualizer.getVirtualItems();
  const lastIndex = rows.at(-1)?.index ?? -1;

  useEffect(() => {
    if (items.length > 0 && lastIndex >= items.length - END_THRESHOLD) onEndReached?.();
  }, [items.length, lastIndex, onEndReached]);

  return (
    <div
      ref={containerRef}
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
            style={{
              height: row.size,
              transform: `translateY(${row.start - scrollMargin}px)`,
            }}
          >
            {renderItem(item, row.index)}
          </div>
        );
      })}
    </div>
  );
}
