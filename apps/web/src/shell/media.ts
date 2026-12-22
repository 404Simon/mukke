import { useCallback, useSyncExternalStore } from "react";

export type LayoutMode = "phone" | "rail" | "full";

export function useMediaQuery(query: string): boolean {
  const subscribe = useCallback(
    (onChange: () => void) => {
      const list = window.matchMedia(query);
      list.addEventListener("change", onChange);
      return () => list.removeEventListener("change", onChange);
    },
    [query],
  );
  return useSyncExternalStore(subscribe, () => window.matchMedia(query).matches);
}

export function useLayoutMode(): LayoutMode {
  const rail = useMediaQuery("(width >= 48rem)");
  const full = useMediaQuery("(width >= 64rem) and (height >= 30rem)");
  const shortLandscape = useMediaQuery("(orientation: landscape) and (height < 30rem)");
  return full ? "full" : rail || shortLandscape ? "rail" : "phone";
}

function subscribeResize(onChange: () => void): () => void {
  window.addEventListener("resize", onChange);
  return () => window.removeEventListener("resize", onChange);
}

function rowHeight(): number {
  const token = getComputedStyle(document.documentElement).getPropertyValue("--row-h");
  return Number.parseFloat(token) || 56;
}

export function useRowHeight(): number {
  return useSyncExternalStore(subscribeResize, rowHeight);
}
