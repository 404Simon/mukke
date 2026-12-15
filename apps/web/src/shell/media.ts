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
  const full = useMediaQuery("(width >= 64rem)");
  return full ? "full" : rail ? "rail" : "phone";
}

export function cssPx(name: string, fallback: number): number {
  const value = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
  return Number.isFinite(value) ? value : fallback;
}

export function afterOverlayClose(run: () => void): void {
  const state: unknown = window.history.state;
  if (state === null || typeof state !== "object" || !("mukkeOverlay" in state)) {
    run();
    return;
  }
  let done = false;
  const finish = (): void => {
    if (done) return;
    done = true;
    window.removeEventListener("popstate", finish);
    run();
  };
  window.addEventListener("popstate", finish);
  window.setTimeout(finish, 300);
}
