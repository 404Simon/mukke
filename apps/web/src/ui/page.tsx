import { useElementScrollRestoration } from "@tanstack/react-router";
import { defaultRangeExtractor, useVirtualizer, type Range, type Virtualizer } from "@tanstack/react-virtual";
import {
  createContext,
  use,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { cn } from "./utils";

interface Scroller {
  ref: RefObject<HTMLDivElement | null>;
  id: string;
}

const ScrollerContext = createContext<Scroller | null>(null);

export function Page({
  id,
  title,
  tone,
  fade = false,
  className,
  children,
}: {
  id: string;
  title?: string;
  tone?: CSSProperties;
  fade?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement | null>(null);
  return (
    <ScrollerContext value={{ ref, id }}>
      <div
        ref={ref}
        data-testid={id}
        data-slot="page"
        data-scroll-restoration-id={id}
        style={tone}
        className={cn(
          "toned @container relative h-full overflow-x-hidden overflow-y-auto overscroll-contain bg-background",
          fade && "inked poster-fade",
        )}
      >
        <div
          aria-hidden="true"
          className="page-bar pointer-events-none sticky top-0 z-20 -mb-(--page-bar) flex h-(--page-bar) items-center bg-background pt-[env(safe-area-inset-top)] pr-28 pl-16 [--page-bar:calc(var(--topbar-height)+env(safe-area-inset-top))]"
        >
          <span className="poster truncate pt-0.5 text-2xl">{title}</span>
        </div>
        <div className={cn("relative min-h-full pb-10", className)}>{children}</div>
      </div>
    </ScrollerContext>
  );
}

export function PageHeader({
  title,
  meta,
  children,
}: {
  title: string;
  meta?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <header className="flex flex-wrap items-end justify-between gap-x-6 gap-y-4 px-(--gutter) pt-[calc(var(--page-top,var(--topbar-height))+env(safe-area-inset-top)+0.5rem)] pb-5 [--gutter:1rem] @2xl:[--gutter:1.75rem]">
      <div className="min-w-0">
        <h1 className="poster text-5xl @2xl:text-7xl">{title}</h1>
        {meta !== undefined && <p className="mt-1.5 text-sm text-muted-foreground tabular">{meta}</p>}
      </div>
      {children !== undefined && (
        <div className="flex flex-wrap items-center gap-2 max-sm:w-full">{children}</div>
      )}
    </header>
  );
}

export function usePageVirtualizer({
  count,
  estimateSize,
  getItemKey,
  pinnedRef,
}: {
  count: number;
  estimateSize: (index: number) => number;
  getItemKey?: (index: number) => string | number;
  pinnedRef?: RefObject<number | null>;
}): {
  containerRef: RefObject<HTMLDivElement | null>;
  virtualizer: Virtualizer<HTMLDivElement, Element>;
  scrollMargin: number;
} {
  const scroller = use(ScrollerContext);
  if (scroller === null) throw new Error("virtual lists need a Page around them");
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [scrollMargin, setScrollMargin] = useState(0);
  const restored = useElementScrollRestoration({ id: scroller.id });
  const hasRows = count > 0;

  useLayoutEffect(() => {
    const container = containerRef.current;
    const page = scroller.ref.current;
    const content = page?.lastElementChild;
    if (container === null || page === null || content === null || content === undefined) return;
    const measure = () => {
      setScrollMargin(
        Math.round(
          container.getBoundingClientRect().top - page.getBoundingClientRect().top + page.scrollTop,
        ),
      );
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(content);
    return () => observer.disconnect();
  }, [scroller.ref, hasRows]);

  const virtualizer = useVirtualizer<HTMLDivElement, Element>({
    count,
    estimateSize,
    getItemKey,
    getScrollElement: () => scroller.ref.current,
    initialOffset: restored?.scrollY ?? 0,
    overscan: 8,
    rangeExtractor: (range) => withPinned(range, pinnedRef?.current ?? null),
    useFlushSync: false,
    scrollMargin,
  });

  return { containerRef, virtualizer, scrollMargin };
}

export function withPinned(range: Range, pinned: number | null): number[] {
  const indexes = defaultRangeExtractor(range);
  return pinned === null || indexes.includes(pinned) ? indexes : [...indexes, pinned].sort((a, b) => a - b);
}

export function useRemeasure(
  virtualizer: Virtualizer<HTMLDivElement, Element>,
  rows: unknown,
  rowHeight: unknown,
): void {
  useEffect(() => {
    virtualizer.measure();
  }, [virtualizer, rows, rowHeight]);
}
