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
