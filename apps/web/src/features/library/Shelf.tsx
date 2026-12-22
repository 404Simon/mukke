import { ChevronLeft, ChevronRight } from "lucide-react";
import { Children, createContext, useRef, type ReactNode } from "react";
import { Button } from "../../ui/button";

const PAGE_FRACTION = 0.85;

export const ShelfContext = createContext("");

export function SectionTitle({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="flex min-h-(--control-h) items-center justify-between gap-3 px-4 @2xl:px-7">
      <h2 className="poster pt-1 text-3xl @2xl:text-4xl">{title}</h2>
      <div className="flex shrink-0 items-center gap-1">{children}</div>
    </div>
  );
}

export function Shelf({
  title,
  testId,
  action,
  children,
}: {
  title: string;
  testId?: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  const rowRef = useRef<HTMLDivElement | null>(null);
  const page = (direction: 1 | -1) => {
    const row = rowRef.current;
    row?.scrollBy({ left: direction * row.clientWidth * PAGE_FRACTION, behavior: "smooth" });
  };
  return (
    <section className="flex flex-col gap-3">
      <SectionTitle title={title}>
        {action}
        <span className="flex [@media(hover:none)]:hidden">
          <Button variant="ghost" size="icon" aria-label={`Scroll ${title} left`} onClick={() => page(-1)}>
            <ChevronLeft />
          </Button>
          <Button variant="ghost" size="icon" aria-label={`Scroll ${title} right`} onClick={() => page(1)}>
            <ChevronRight />
          </Button>
        </span>
      </SectionTitle>
      <div
        ref={rowRef}
        data-testid={testId}
        className="no-scrollbar flex snap-x gap-3.5 overflow-x-auto overscroll-x-contain scroll-px-4 px-4 @2xl:scroll-px-7 @2xl:gap-5 @2xl:px-7"
      >
        <ShelfContext value={title}>
          {Children.map(children, (child) => (
            <div className="w-[9.5rem] shrink-0 snap-start @2xl:w-[11.5rem]">{child}</div>
          ))}
        </ShelfContext>
      </div>
    </section>
  );
}
