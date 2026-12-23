import type { ReactNode } from "react";
import { useHeroTarget } from "../../shell/motion";
import { cn } from "../../ui/utils";

export const HEADER_COVER_SIZES = "(min-width: 672px) 288px, 62vw";

export function titleSize(title: string): string {
  if (title.length <= 14) return "text-7xl @2xl:text-8xl @5xl:text-[9rem]";
  if (title.length <= 28) return "text-6xl @2xl:text-7xl @5xl:text-[7.5rem]";
  return "text-5xl @2xl:text-6xl @5xl:text-7xl";
}

export function CollectionHeader({
  title,
  cover,
  round = false,
  heading,
  titleTestId,
  meta,
  actions,
}: {
  title: string;
  cover: ReactNode;
  round?: boolean;
  heading?: ReactNode;
  titleTestId?: string;
  meta: ReactNode;
  actions: ReactNode;
}) {
  const hero = useHeroTarget();
  return (
      <header className="relative flex flex-col gap-5 px-4 pt-[calc(var(--topbar-height)+env(safe-area-inset-top)+0.25rem)] pb-6 @2xl:flex-row @2xl:items-end @2xl:gap-8 @2xl:px-7 @2xl:pt-[calc(var(--topbar-height)+1.25rem)]">
        <div
          ref={hero}
          className={cn(
            "aspect-square w-[min(62cqw,34dvh)] shrink-0 overflow-hidden shadow-2xl *:size-full @2xl:w-56 @5xl:w-72",
            round ? "rounded-full" : "rounded-lg",
          )}
        >
          {cover}
        </div>
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <div className="min-w-0">
            {heading ?? (
              <h1
                data-testid={titleTestId}
                className={cn("poster line-clamp-3 pt-1 break-words", titleSize(title))}
              >
                {title}
              </h1>
            )}
            <div className="mt-2.5 flex flex-wrap items-center gap-x-2 text-foreground/80 tabular">{meta}</div>
          </div>
          <div className="flex flex-wrap items-center gap-2">{actions}</div>
        </div>
      </header>
  );
}

export function Dot() {
  return <span aria-hidden="true">·</span>;
}
