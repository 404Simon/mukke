import type { DialogRootProps } from "@base-ui/react/dialog";
import { createContext, useContext, useEffect, useRef, useState } from "react";

export const OverlayCloseContext = createContext<() => void>(() => {});

export function useOverlayClose(): () => void {
  return useContext(OverlayCloseContext);
}

export function overlayCloseDetails(): Parameters<
  NonNullable<DialogRootProps["onOpenChange"]>
>[1] {
  return {
    reason: "none",
    event: new PopStateEvent("popstate"),
    cancel: () => {},
    allowPropagation: () => {},
    isCanceled: false,
    isPropagationAllowed: false,
    trigger: undefined,
    preventUnmountOnClose: () => {},
  };
}

const overlayStack: string[] = [];
let overlayCounter = 0;

function overlayStateId(): unknown {
  const state: unknown = history.state;
  return state !== null && typeof state === "object"
    ? (state as { mukkeOverlay?: unknown }).mukkeOverlay
    : undefined;
}

function removeFromStack(id: string): void {
  const index = overlayStack.lastIndexOf(id);
  if (index >= 0) overlayStack.splice(index, 1);
}

export function useBackDismiss(open: boolean, close: () => void): void {
  const [id] = useState(() => {
    overlayCounter += 1;
    return `mukke-overlay-${overlayCounter}`;
  });
  const closeRef = useRef(close);
  closeRef.current = close;
  const pushedRef = useRef(false);
  const suppressRef = useRef(false);
  const releaseTimerRef = useRef<number | null>(null);

  const release = (): void => {
    if (releaseTimerRef.current !== null) {
      window.clearTimeout(releaseTimerRef.current);
      releaseTimerRef.current = null;
    }
    if (!pushedRef.current) return;
    pushedRef.current = false;
    removeFromStack(id);
    if (overlayStateId() !== id) return;
    suppressRef.current = true;
    const consume = (): void => {
      suppressRef.current = false;
      window.removeEventListener("popstate", consume);
    };
    window.addEventListener("popstate", consume);
    history.back();
  };
  const releaseRef = useRef(release);
  releaseRef.current = release;

  useEffect(() => {
    if (!open) {
      releaseRef.current();
      return;
    }
    if (releaseTimerRef.current !== null) {
      window.clearTimeout(releaseTimerRef.current);
      releaseTimerRef.current = null;
    } else if (!pushedRef.current) {
      const state: unknown = history.state;
      const base =
        state !== null && typeof state === "object" ? (state as object) : {};
      history.pushState({ ...base, mukkeOverlay: id }, "");
      pushedRef.current = true;
      overlayStack.push(id);
    }
    const onPopState = (): void => {
      if (suppressRef.current) return;
      if (overlayStack[overlayStack.length - 1] !== id) return;
      if (overlayStateId() === id) return;
      pushedRef.current = false;
      removeFromStack(id);
      closeRef.current();
    };
    window.addEventListener("popstate", onPopState);
    return () => {
      window.removeEventListener("popstate", onPopState);
      releaseTimerRef.current = window.setTimeout(() => releaseRef.current(), 0);
    };
  }, [id, open]);
}
