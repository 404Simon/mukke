import type { AlbumDetail, Id, Track } from "./types";

const ARTWORK_SIZES = [96, 256, 512, 1024] as const;

export interface MediaSessionActions {
  play(): void;
  pause(): void;
  seek(positionMs: number): void;
  seekBy(deltaMs: number): void;
  next(): void;
  previous(): void;
}

export class MediaSessionController {
  private readonly session: MediaSession | undefined;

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
    if (!(durationMs > 0)) return;
    const duration = durationMs / 1000;
    const position = Math.max(0, Math.min(positionMs / 1000, duration));
    try {
      this.session.setPositionState({ duration, playbackRate: 1, position });
    } catch {
      return;
    }
  }

  clear(): void {
    if (this.session === undefined) return;
    this.session.metadata = null;
    this.session.playbackState = "none";
  }

  private setAction(action: MediaSessionAction, handler: MediaSessionActionHandler): void {
    try {
      this.session?.setActionHandler(action, handler);
    } catch {
      return;
    }
  }
}
