import { useElementScrollRestoration } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, type ReactNode } from "react";
import { cn } from "./utils";

export interface VirtualListProps<T> {
  items: readonly T[];
  rowHeight: number | ((index: number) => number);
  getKey: (item: T, index: number) => string;
  renderItem: (item: T, index: number) => ReactNode;
  className?: string;
  onEndReached?: () => void;
  endThreshold?: number;
  footer?: ReactNode;
  testId?: string;
}

export function VirtualList<T>({
  items,
  rowHeight,
  getKey,
  renderItem,
  className,
  onEndReached,
  endThreshold = 8,
  footer,
  testId,
}: VirtualListProps<T>) {
  const parentRef = useRef<HTMLDivElement | null>(null);
  const restored = useElementScrollRestoration({ id: testId, getElement: () => parentRef.current });
  const virtualizer = useVirtualizer({
    initialOffset: restored?.scrollY ?? 0,
    count: items.length,
    getScrollElement: () => parentRef.current,
    estimateSize: typeof rowHeight === "number" ? () => rowHeight : rowHeight,
    overscan: 12,
    useFlushSync: false,
  });
  const virtualItems = virtualizer.getVirtualItems();
  const lastIndex = virtualItems.at(-1)?.index ?? -1;

  useEffect(() => {
    if (onEndReached === undefined || items.length === 0) return;
    if (lastIndex >= items.length - endThreshold) onEndReached();
  }, [endThreshold, items.length, lastIndex, onEndReached]);

  return (
    <div
      ref={parentRef}
      data-testid={testId}
      data-scroll-restoration-id={testId}
      className={cn("h-full overflow-auto overscroll-contain", className)}
    >
      <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
        {virtualItems.map((virtualRow) => {
          const item = items[virtualRow.index];
          if (item === undefined) return null;
          return (
            <div
              key={getKey(item, virtualRow.index)}
              className="absolute top-0 left-0 w-full"
              style={{ height: virtualRow.size, transform: `translateY(${virtualRow.start}px)` }}
            >
              {renderItem(item, virtualRow.index)}
            </div>
          );
        })}
      </div>
      {footer}
    </div>
  );
}
