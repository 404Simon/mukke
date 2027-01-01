import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent as ReactDragEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  type TouchEvent as ReactTouchEvent,
} from "react";
import { closestElement } from "./utils";

const HOLD_MS = 280;
const SLOP_PX = 6;
const SCROLL_EDGE_PX = 64;
const SCROLL_STEP_PX = 14;
const SETTLE_MS = 180;
const CONTROLS = "button, input, textarea, select";

export interface Slot {
  start: number;
  size: number;
}

export interface SortDrag {
  from: number;
  to: number;
  settling: boolean;
}

export interface SortableOptions {
  count: number;
  first?: number;
  slot: (index: number) => Slot;
  onDrop: (from: number, to: number) => void;
  onHold?: (row: HTMLElement) => void;
}

interface Press {
  pointerId: number;
  index: number;
  row: HTMLElement;
  x: number;
  y: number;
  touch: boolean;
  grabbedAt: number;
  timer: number | undefined;
  frame: number;
  lifted: boolean;
  moved: boolean;
}

export function dropIndex(from: number, distance: number, count: number, first: number, slot: (index: number) => Slot): number {
  const origin = slot(from);
  const centre = origin.start + origin.size / 2 + distance;
  const middle = (index: number) => slot(index).start + slot(index).size / 2;
  let to = from;
  while (to < count - 1 && centre > middle(to + 1)) to += 1;
  while (to > first && centre < middle(to - 1)) to -= 1;
  return to;
}

export function dropOffset(from: number, to: number, slot: (index: number) => Slot): number {
  const target = slot(to);
  const origin = slot(from);
  return to > from ? target.start + target.size - origin.size - origin.start : target.start - origin.start;
}

function scrollParent(element: HTMLElement): HTMLElement {
  let parent = element.parentElement;
  while (parent !== null && !/auto|scroll/.test(getComputedStyle(parent).overflowY)) parent = parent.parentElement;
  return parent ?? document.documentElement;
}

export function useSortable(listRef: RefObject<HTMLElement | null>, options: SortableOptions) {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const pressRef = useRef<Press | null>(null);
  const [drag, setDrag] = useState<SortDrag | null>(null);

  const follow = useCallback(
    (press: Press) => {
      const list = listRef.current;
      if (list === null) return;
      const { count, first = 0, slot } = optionsRef.current;
      const distance = press.y - list.getBoundingClientRect().top - press.grabbedAt;
      list.style.setProperty("--drag", `${distance}px`);
      const to = dropIndex(press.index, distance, count, first, slot);
      setDrag((current) => (current?.to === to ? current : { from: press.index, to, settling: false }));
    },
    [listRef],
  );

  const autoscroll = useCallback(() => {
    const press = pressRef.current;
    const list = listRef.current;
    if (press === null || !press.lifted || list === null) return;
    const scroller = scrollParent(list);
    const { top, bottom } = scroller.getBoundingClientRect();
    if (press.moved && press.y < top + SCROLL_EDGE_PX) scroller.scrollTop -= SCROLL_STEP_PX;
    else if (press.moved && press.y > bottom - SCROLL_EDGE_PX) scroller.scrollTop += SCROLL_STEP_PX;
    follow(press);
    press.frame = requestAnimationFrame(autoscroll);
  }, [follow, listRef]);

  const lift = useCallback(
    (press: Press) => {
      const list = listRef.current;
      if (list === null) return;
      press.lifted = true;
      press.grabbedAt = press.y - list.getBoundingClientRect().top;
      press.row.setPointerCapture(press.pointerId);
      if (press.touch && "vibrate" in navigator) navigator.vibrate(10);
      autoscroll();
    },
    [autoscroll, listRef],
  );

  const release = useCallback((): Press | null => {
    const press = pressRef.current;
    pressRef.current = null;
    if (press === null) return null;
    window.clearTimeout(press.timer);
    cancelAnimationFrame(press.frame);
    return press;
  }, []);

  const settle = useCallback(
    (press: Press, commit: boolean) => {
      const list = listRef.current;
      const { count, first = 0, slot, onDrop, onHold } = optionsRef.current;
      if (list === null) return;
      const distance = press.y - list.getBoundingClientRect().top - press.grabbedAt;
      const to = commit ? dropIndex(press.index, distance, count, first, slot) : press.index;
      list.style.setProperty("--drag", `${dropOffset(press.index, to, slot)}px`);
      setDrag({ from: press.index, to, settling: true });
      const swallow = (event: MouseEvent) => event.stopPropagation();
      window.addEventListener("click", swallow, { capture: true, once: true });
      window.setTimeout(() => {
        window.removeEventListener("click", swallow, { capture: true });
        setDrag(null);
        if (to !== press.index) onDrop(press.index, to);
        else if (commit && press.touch && !press.moved) onHold?.(press.row);
      }, SETTLE_MS);
    },
    [listRef],
  );

  useEffect(() => {
    const onMove = (event: PointerEvent) => {
      const press = pressRef.current;
      if (press === null || press.pointerId !== event.pointerId) return;
      const dx = Math.abs(event.clientX - press.x);
      const dy = Math.abs(event.clientY - press.y);
      if (press.lifted) {
        press.moved ||= dy > SLOP_PX;
        press.y = event.clientY;
        return;
      }
      if (Math.max(dx, dy) <= SLOP_PX) return;
      if (press.touch) release();
      else {
        lift(press);
        press.moved = true;
        press.y = event.clientY;
      }
    };
    const onUp = (event: PointerEvent) => {
      if (pressRef.current?.pointerId !== event.pointerId) return;
      const press = release();
      if (press !== null) press.y = event.clientY;
      if (press?.lifted === true) settle(press, event.type === "pointerup");
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || pressRef.current?.lifted !== true) return;
      event.stopPropagation();
      const press = release();
      if (press !== null) settle(press, false);
    };
    const holdScroll = (event: TouchEvent) => {
      if (pressRef.current?.lifted === true && event.cancelable) event.preventDefault();
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    window.addEventListener("keydown", onKeyDown, { capture: true });
    window.addEventListener("touchmove", holdScroll, { passive: false });
    return () => {
      release();
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
      window.removeEventListener("keydown", onKeyDown, { capture: true });
      window.removeEventListener("touchmove", holdScroll);
    };
  }, [lift, release, settle]);

  const onPointerDown = useCallback(
    (event: ReactPointerEvent<HTMLElement>) => {
      const row = closestElement(event.target, "[data-sort-index]");
      const control = closestElement(event.target, CONTROLS);
      if (row === null || !event.isPrimary || event.button !== 0 || control !== null) return;
      release();
      const press: Press = {
        pointerId: event.pointerId,
        index: Number(row.dataset.sortIndex),
        row,
        x: event.clientX,
        y: event.clientY,
        touch: event.pointerType !== "mouse",
        grabbedAt: 0,
        timer: undefined,
        frame: 0,
        lifted: false,
        moved: false,
      };
      if (press.touch) press.timer = window.setTimeout(() => lift(press), HOLD_MS);
      pressRef.current = press;
    },
    [lift, release],
  );

  const listProps = {
    onPointerDown,
    onDragStart: (event: ReactDragEvent) => event.preventDefault(),
    onTouchStart: (event: ReactTouchEvent) => {
      if (closestElement(event.target, "[data-sort-index]") !== null) event.stopPropagation();
    },
    onContextMenu: (event: ReactMouseEvent) => {
      if (pressRef.current?.touch !== true) return;
      event.preventDefault();
      event.stopPropagation();
    },
  };

  const rowStyle = (index: number, start: number): CSSProperties => {
    if (drag === null) return { transform: `translateY(${start}px)` };
    const { from, to } = drag;
    if (index === from) {
      return {
        transform: `translateY(calc(${start}px + var(--drag))) scale(${drag.settling ? 1 : 1.02})`,
        transition: drag.settling ? `transform ${SETTLE_MS}ms var(--ease-out)` : undefined,
        zIndex: 10,
      };
    }
    const size = optionsRef.current.slot(from).size;
    const shift = index > from && index <= to ? -size : index < from && index >= to ? size : 0;
    return {
      transform: `translateY(${start + shift}px)`,
      transition: "transform var(--quick) var(--ease-out)",
    };
  };

  return { drag, listProps, rowStyle };
}
