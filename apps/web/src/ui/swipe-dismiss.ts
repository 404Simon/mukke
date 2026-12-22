import {
  useRef,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";

export interface SwipeDismissOptions {
  axis: "x" | "y";
  direction: 1 | -1;
  targetRef: RefObject<HTMLElement | null>;
  onClose: () => void;
  accept?: (event: ReactPointerEvent<HTMLElement>) => boolean;
}

interface DragState {
  pointerId: number;
  startX: number;
  startY: number;
  startTime: number;
}

export function useSwipeDismiss({
  axis,
  direction,
  targetRef,
  onClose,
  accept,
}: SwipeDismissOptions) {
  const dragRef = useRef<DragState | null>(null);

  const onPointerDown = (event: ReactPointerEvent<HTMLElement>): void => {
    if (dragRef.current !== null) return;
    if (accept !== undefined && !accept(event)) return;
    const target = event.target;
    if (
      target instanceof HTMLElement &&
      target.closest("button, a, input, textarea, select, [role='button']")
    ) {
      return;
    }
    dragRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      startTime: event.timeStamp,
    };
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // synthetic events have no active pointer to capture
    }
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLElement>): void => {
    const drag = dragRef.current;
    if (drag === null || drag.pointerId !== event.pointerId) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    const along = axis === "y" ? dy : dx;
    const across = axis === "y" ? dx : dy;
    if (Math.abs(across) > Math.abs(along)) return;
    const element = targetRef.current;
    if (element === null) return;
    const distance = Math.max(0, along * direction);
    element.style.transitionDuration = "0s";
    element.style.transform =
      axis === "y"
        ? `translateY(${distance}px)`
        : `translateX(${distance * direction}px)`;
  };

  const end = (event: ReactPointerEvent<HTMLElement>, cancelled: boolean): void => {
    const drag = dragRef.current;
    if (drag === null || drag.pointerId !== event.pointerId) return;
    dragRef.current = null;
    const element = targetRef.current;
    if (element !== null) {
      element.style.transitionDuration = "";
      element.style.transform = "";
    }
    if (cancelled) return;
    const raw =
      axis === "y"
        ? event.clientY - drag.startY
        : event.clientX - drag.startX;
    const across =
      axis === "y"
        ? event.clientX - drag.startX
        : event.clientY - drag.startY;
    const along = raw * direction;
    const elapsed = Math.max(1, event.timeStamp - drag.startTime);
    if (
      along > 0 &&
      Math.abs(across) <= Math.abs(raw) &&
      (along > 80 || along / elapsed > 0.5)
    ) {
      onClose();
    }
  };

  return {
    onPointerDown,
    onPointerMove,
    onPointerUp: (event: ReactPointerEvent<HTMLElement>) => end(event, false),
    onPointerCancel: (event: ReactPointerEvent<HTMLElement>) => end(event, true),
  };
}
