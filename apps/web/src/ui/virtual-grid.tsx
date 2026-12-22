import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { usePageVirtualizer } from "./page";

const COMPACT_WIDTH = 672;

export interface VirtualGridProps<T> {
  items: readonly T[];
  getKey: (item: T) => string;
  renderItem: (item: T, width: number) => ReactNode;
  captionRem: number;
  compactColumns?: number;
  minColumnRem?: number;
  testId?: string;
}

function rootFontSize(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
}

export function VirtualGrid<T>({
  items,
  getKey,
  renderItem,
  captionRem,
  compactColumns = 2,
  minColumnRem = 11,
  testId,
}: VirtualGridProps<T>) {
  const [width, setWidth] = useState(0);
  const anchorRef = useRef(0);
  const rem = rootFontSize();
  const compact = width < COMPACT_WIDTH;
  const gap = compact ? 14 : 1.5 * rem;
  const columns = compact
    ? compactColumns
    : Math.max(compactColumns, Math.floor((width + gap) / (minColumnRem * rem + gap)));
  const columnWidth = Math.max(0, (width - gap * (columns - 1)) / columns);
  const rowHeight = columnWidth + captionRem * rem + gap;
  const { containerRef, virtualizer, scrollMargin } = usePageVirtualizer({
    count: width === 0 ? 0 : Math.ceil(items.length / columns),
    estimateSize: () => rowHeight,
  });
  const rows = virtualizer.getVirtualItems();

  useLayoutEffect(() => {
    const container = containerRef.current;
    if (container === null) return;
    const measure = () => setWidth(container.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(container);
    return () => observer.disconnect();
  }, [containerRef]);

  useEffect(() => {
    virtualizer.measure();
    const firstItem = anchorRef.current;
    if (firstItem > 0) virtualizer.scrollToIndex(Math.floor(firstItem / columns), { align: "start" });
  }, [virtualizer, rowHeight, columns]);

  useEffect(() => {
    const offset = (virtualizer.scrollOffset ?? 0) - scrollMargin;
    anchorRef.current = offset <= 0 ? 0 : Math.floor(offset / rowHeight) * columns;
  });

  return (
    <div className="px-(--gutter) [--gutter:1rem] @2xl:[--gutter:1.75rem]">
      <div
        ref={containerRef}
        data-testid={testId}
        className="relative"
        style={{ height: virtualizer.getTotalSize() }}
      >
        {rows.map((row) => (
          <div
            key={row.key}
            className="absolute inset-x-0 top-0 grid"
            style={{
              height: row.size,
              gap,
              gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
              transform: `translateY(${row.start - scrollMargin}px)`,
            }}
          >
            {items.slice(row.index * columns, (row.index + 1) * columns).map((item) => (
              <div key={getKey(item)} className="min-w-0">
                {renderItem(item, Math.ceil(columnWidth))}
              </div>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
