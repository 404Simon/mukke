import { flushSync } from "react-dom";

export function transitionNavigate(update: () => void): void {
  const reducedMotion =
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (typeof document.startViewTransition === "function" && !reducedMotion) {
    document.startViewTransition(() => {
      flushSync(update);
    });
    return;
  }
  update();
}

let openNowPlaying: (() => void) | null = null;

export function setOpenNowPlaying(handler: (() => void) | null): () => void {
  openNowPlaying = handler;
  return () => {
    if (openNowPlaying === handler) openNowPlaying = null;
  };
}

export function openNowPlayingView(): void {
  openNowPlaying?.();
}
