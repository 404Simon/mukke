import type { AlbumDetail, Id, Track } from "./types";

const ARTWORK_SIZES = [96, 256, 512, 1024] as const;

export interface MediaSessionActions {
  play(): void;
  pause(): void;
  seek(positionMs: number): void;
  seekBy(deltaMs: number): void;
  next(): void;
  previous(): void;
  // Fresh position for the 1s refresh; in eternal mode this is the scheduler position.
  position?: () => { positionMs: number; durationMs: number };
}

const REFRESH_INTERVAL_MS = 1000;

export class MediaSessionController {
  private readonly session: MediaSession | undefined;
  private refreshTimer: number | undefined;
  private lastPositionMs = 0;
  private lastDurationMs = 0;

  constructor(
    private readonly actions: MediaSessionActions,
    private readonly artworkUrl: (id: Id, size: number) => string,
  ) {
    const navigatorRef = typeof navigator === "undefined" ? undefined : navigator;
    this.session =
      navigatorRef !== undefined && "mediaSession" in navigatorRef
        ? navigatorRef.mediaSession
        : undefined;
    if (this.session === undefined) return;
    this.setAction("play", () => this.actions.play());
    this.setAction("pause", () => this.actions.pause());
    this.setAction("stop", () => {
      this.actions.pause();
      this.actions.seek(0);
    });
    this.setAction("seekto", (details) => {
      if (details.seekTime !== undefined) this.actions.seek(details.seekTime * 1000);
    });
    this.setAction("seekbackward", (details) => {
      this.actions.seekBy(-(details.seekOffset ?? 10) * 1000);
    });
    this.setAction("seekforward", (details) => {
      this.actions.seekBy((details.seekOffset ?? 10) * 1000);
    });
    this.setAction("nexttrack", () => this.actions.next());
    this.setAction("previoustrack", () => this.actions.previous());
  }

  setMetadata(track: Track, detail?: AlbumDetail): void {
    if (this.session === undefined || typeof MediaMetadata === "undefined") return;
    const artworkId = track.artworkId ?? detail?.album.artworkId ?? undefined;
    this.session.metadata = new MediaMetadata({
      title: track.title,
      artist: detail?.artist.name ?? "",
      album: detail?.album.title ?? "",
      artwork:
        artworkId === undefined
          ? []
          : ARTWORK_SIZES.map((size) => ({
              src: this.artworkUrl(artworkId, size),
              sizes: `${size}x${size}`,
              type: "image/webp",
            })),
    });
  }

  setPlayback(playing: boolean, positionMs: number, durationMs: number): void {
    if (this.session === undefined) return;
    this.session.playbackState = playing ? "playing" : "paused";
    this.refreshPosition(positionMs, durationMs);
    if (playing) this.startRefresh();
    else this.stopRefresh();
  }

  refreshPosition(positionMs?: number, durationMs?: number): void {
    if (this.session === undefined) return;
    if (positionMs !== undefined && durationMs !== undefined) {
      this.lastPositionMs = positionMs;
      this.lastDurationMs = durationMs;
    } else if (this.actions.position !== undefined) {
      const current = this.actions.position();
      this.lastPositionMs = current.positionMs;
      this.lastDurationMs = current.durationMs;
    }
    if (!(this.lastDurationMs > 0)) return;
    const duration = this.lastDurationMs / 1000;
    const position = Math.max(0, Math.min(this.lastPositionMs / 1000, duration));
    try {
      this.session.setPositionState({ duration, playbackRate: 1, position });
    } catch {
      return;
    }
  }

  clear(): void {
    this.stopRefresh();
    if (this.session === undefined) return;
    this.session.metadata = null;
    this.session.playbackState = "none";
  }

  private startRefresh(): void {
    if (this.refreshTimer !== undefined || this.actions.position === undefined) return;
    if (typeof window === "undefined") return;
    this.refreshTimer = window.setInterval(() => this.refreshPosition(), REFRESH_INTERVAL_MS);
  }

  private stopRefresh(): void {
    if (this.refreshTimer === undefined) return;
    window.clearInterval(this.refreshTimer);
    this.refreshTimer = undefined;
  }

  private setAction(action: MediaSessionAction, handler: MediaSessionActionHandler): void {
    try {
      this.session?.setActionHandler(action, handler);
    } catch {
      return;
    }
  }
}
