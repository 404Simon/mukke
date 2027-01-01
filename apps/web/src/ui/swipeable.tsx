import type { LucideIcon } from "lucide-react";
import { useRef, type PointerEvent, type ReactNode } from "react";
import { cn } from "./utils";

const SLOP_PX = 8;
const ARM_PX = 72;
const STRETCH = 0.35;

export interface SwipeAction {
  icon: LucideIcon;
  run: () => void;
  dismisses?: boolean;
}

interface Swipe {
  pointerId: number;
  startX: number;
  startY: number;
  active: boolean;
  armed: boolean;
}

function swipeOffset(distance: number, action: SwipeAction | undefined): number {
  if (action === undefined) return 0;
  if (action.dismisses === true) return distance;
  const beyond = Math.max(0, Math.abs(distance) - ARM_PX);
  return Math.sign(distance) * (Math.min(Math.abs(distance), ARM_PX) + beyond * STRETCH);
}

function Reveal({ action, side }: { action: SwipeAction; side: "left" | "right" }) {
  const Icon = action.icon;
  return (
    <span
      aria-hidden="true"
      className={cn(
        "pointer-events-none absolute inset-y-0 hidden w-(--reveal) items-center overflow-hidden rounded-lg bg-foreground/10 px-6 transition-colors duration-(--quick) group-data-[armed]/swipe:bg-primary group-data-[armed]/swipe:text-primary-foreground",
        side === "left"
          ? "left-0 justify-start group-data-[swipe=right]/swipe:flex"
          : "right-0 justify-end group-data-[swipe=left]/swipe:flex",
      )}
    >
      <Icon className="size-5 shrink-0 transition-transform duration-(--quick) group-data-[armed]/swipe:scale-125" />
    </span>
  );
}

export function Swipeable({
  right,
  left,
  className,
  children,
}: {
  right?: SwipeAction;
  left?: SwipeAction;
  className?: string;
  children: ReactNode;
}) {
  const rootRef = useRef<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLDivElement | null>(null);
  const swipeRef = useRef<Swipe | null>(null);

  const actionFor = (distance: number) => (distance > 0 ? right : left);

  const paint = (offset: number) => {
    const root = rootRef.current;
    if (root === null || contentRef.current === null) return;
    root.style.setProperty("--reveal", `${Math.abs(offset)}px`);
    contentRef.current.style.transform = `translateX(${offset}px)`;
  };

  const slide = async (from: number, to: number) => {
    const content = contentRef.current;
    if (content === null) return;
    content.style.transform = "";
    const timing = { duration: 220, easing: "cubic-bezier(0.32, 0.72, 0, 1)" };
    const reveal = rootRef.current?.querySelectorAll<HTMLElement>(":scope > span") ?? [];
    for (const span of reveal) {
      span.animate([{ width: `${Math.abs(from)}px` }, { width: `${Math.abs(to)}px` }], timing);
    }
    await content
      .animate([{ transform: `translateX(${from}px)` }, { transform: `translateX(${to}px)` }], timing)
      .finished.catch(() => undefined);
  };

  const finish = async (distance: number, armed: boolean) => {
    const root = rootRef.current;
    const action = actionFor(distance);
    if (root === null) return;
    if (armed && action?.dismisses === true) {
      await slide(distance, Math.sign(distance) * root.clientWidth);
      action.run();
    } else {
      if (armed) action?.run();
      await slide(swipeOffset(distance, action), 0);
    }
    if (swipeRef.current !== null) return;
    delete root.dataset.swipe;
    delete root.dataset.armed;
  };

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.pointerType === "mouse" || !event.isPrimary) return;
    swipeRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
      armed: false,
    };
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const swipe = swipeRef.current;
    const root = rootRef.current;
    if (swipe === null || root === null || swipe.pointerId !== event.pointerId) return;
    const distance = event.clientX - swipe.startX;
    if (!swipe.active) {
      const across = Math.abs(event.clientY - swipe.startY);
      if (across > SLOP_PX && across > Math.abs(distance)) swipeRef.current = null;
      if (Math.abs(distance) <= SLOP_PX || Math.abs(distance) <= across) return;
      swipe.active = true;
      root.setPointerCapture(event.pointerId);
    }
    const action = actionFor(distance);
    const armed = action !== undefined && Math.abs(distance) >= ARM_PX;
    if (armed && !swipe.armed && "vibrate" in navigator) navigator.vibrate(8);
    swipe.armed = armed;
    root.dataset.swipe = distance > 0 ? "right" : "left";
    root.toggleAttribute("data-armed", armed);
    paint(swipeOffset(distance, action));
  };

  const onPointerEnd = (event: PointerEvent<HTMLDivElement>) => {
    const swipe = swipeRef.current;
    if (swipe === null || swipe.pointerId !== event.pointerId) return;
    swipeRef.current = null;
    if (!swipe.active) return;
    void finish(event.clientX - swipe.startX, swipe.armed && event.type === "pointerup");
  };

  return (
    <div
      ref={rootRef}
      className={cn("group/swipe relative touch-pan-y overflow-x-clip", className)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerEnd}
      onPointerCancel={onPointerEnd}
    >
      {right !== undefined && <Reveal action={right} side="left" />}
      {left !== undefined && <Reveal action={left} side="right" />}
      <div ref={contentRef}>{children}</div>
    </div>
  );
}
