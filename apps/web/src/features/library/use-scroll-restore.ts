import { useEffect, useRef, type RefObject } from "react";

const offsets = new Map<string, number>();

interface ScrollToOffset {
  scrollToOffset: (offset: number) => void;
}

// Saves a scroller's scrollTop per pathname+list id and restores it once after mount.
export function useScrollRestore(
  listId: string,
  scrollerRef: RefObject<HTMLElement | null>,
  virtualizer: ScrollToOffset | null,
): void {
  const keyRef = useRef("");
  const restoredKeyRef = useRef("");
  const attachedRef = useRef<HTMLElement | null>(null);
  const handlerRef = useRef<(() => void) | null>(null);
  const virtualizerRef = useRef(virtualizer);
  virtualizerRef.current = virtualizer;
  if (handlerRef.current === null) {
    let raf = 0;
    handlerRef.current = () => {
      if (raf !== 0) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const element = attachedRef.current;
        if (element !== null && keyRef.current !== "") {
          offsets.set(keyRef.current, element.scrollTop);
        }
      });
    };
  }

  const key = `${window.location.pathname}:${listId}`;
  keyRef.current = key;

  useEffect(() => {
    const element = scrollerRef.current;
    const handler = handlerRef.current;
    if (element === null || handler === null) return;
    if (attachedRef.current !== element) {
      attachedRef.current?.removeEventListener("scroll", handler);
      attachedRef.current = element;
      element.addEventListener("scroll", handler, { passive: true });
    }
    if (restoredKeyRef.current === keyRef.current) return;
    restoredKeyRef.current = keyRef.current;
    const saved = offsets.get(keyRef.current) ?? 0;
    if (saved <= 0) return;
    requestAnimationFrame(() => {
      if (scrollerRef.current !== element) return;
      if (virtualizerRef.current !== null) {
        virtualizerRef.current.scrollToOffset(saved);
      } else {
        element.scrollTop = saved;
      }
    });
  });

  useEffect(
    () => () => {
      const handler = handlerRef.current;
      if (handler !== null) attachedRef.current?.removeEventListener("scroll", handler);
      attachedRef.current = null;
    },
    [],
  );
}
