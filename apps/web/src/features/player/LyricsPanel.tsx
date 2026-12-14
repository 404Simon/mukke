import { MicVocal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import type { components } from "../../api/types";
import { player } from "../../audio";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";
import { findActiveLine } from "./player-utils";

type Lyrics = components["schemas"]["Lyrics"];
type LyricLine = components["schemas"]["LyricLine"];

type LyricsState =
  | { status: "empty" }
  | { status: "loading" }
  | { status: "none" }
  | { status: "error" }
  | { status: "ready"; lyrics: Lyrics };

const MANUAL_SCROLL_PAUSE_MS = 5000;

const SOURCE_LABEL: Record<Lyrics["source"], string> = {
  sidecar: "Sidecar",
  embedded: "Embedded",
  lrclib: "lrclib",
};

export function LyricsPanel({ className }: { className?: string }) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const [state, setState] = useState<LyricsState>({ status: "empty" });
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const lineRefs = useRef(new Map<number, HTMLButtonElement>());
  const manualUntilRef = useRef(0);
  const suppressScrollRef = useRef(0);

  useEffect(() => {
    if (trackId === null) {
      setState({ status: "empty" });
      return;
    }
    let cancelled = false;
    setState({ status: "loading" });
    lineRefs.current.clear();
    void api
      .GET("/api/v1/tracks/{id}/lyrics", { params: { path: { id: trackId } } })
      .then((result) => {
        if (cancelled) return;
        if (result.response.status === 404) {
          setState({ status: "none" });
          return;
        }
        if (!result.response.ok || result.data === undefined) {
          setState({ status: "error" });
          return;
        }
        setState({ status: "ready", lyrics: result.data });
      })
      .catch(() => {
        if (!cancelled) setState({ status: "error" });
      });
    return () => {
      cancelled = true;
    };
  }, [trackId]);

  const syncedLines = state.status === "ready" && state.lyrics.synced ? state.lyrics.lines : null;

  useEffect(() => {
    if (syncedLines === null) return;
    let frame = 0;
    let lastActive = -1;
    const tick = () => {
      const positionMs = player.position().positionMs;
      const next = findActiveLine(syncedLines, positionMs);
      if (next !== lastActive) {
        const previous = lineRefs.current.get(lastActive);
        previous?.removeAttribute("data-active");
        previous?.removeAttribute("aria-current");
        const active = lineRefs.current.get(next);
        active?.setAttribute("data-active", "");
        active?.setAttribute("aria-current", "true");
        lastActive = next;
        const viewport = viewportRef.current;
        if (
          active !== undefined &&
          viewport !== null &&
          performance.now() >= manualUntilRef.current
        ) {
          suppressScrollRef.current = performance.now() + 150;
          const top =
            active.offsetTop - viewport.clientHeight / 2 + active.clientHeight / 2;
          viewport.scrollTo({ top: Math.max(0, top) });
        }
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [syncedLines]);

  const markManualScroll = () => {
    manualUntilRef.current = performance.now() + MANUAL_SCROLL_PAUSE_MS;
  };

  if (state.status === "empty") {
    return (
      <div data-testid="lyrics-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<MicVocal className="size-5" />}
          title="No track playing"
          description="Play a track to see its lyrics here."
        />
      </div>
    );
  }
  if (state.status === "loading") {
    return (
      <div
        data-testid="lyrics-panel"
        className={cn("grid h-full place-items-center p-3", className)}
      >
        <Spinner />
      </div>
    );
  }
  if (state.status === "none" || state.status === "error") {
    return (
      <div data-testid="lyrics-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<MicVocal className="size-5" />}
          title={state.status === "none" ? "No lyrics" : "Couldn't load lyrics"}
          description={
            state.status === "none"
              ? "This track has no lyrics."
              : "Try again when the connection is back."
          }
        />
      </div>
    );
  }

  const lyrics = state.lyrics;
  return (
    <div
      data-testid="lyrics-panel"
      className={cn("flex h-full min-h-0 flex-col", className)}
    >
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border px-3 py-2">
        <p className="text-sm font-medium">Lyrics</p>
        <p className="text-xs text-muted-foreground">
          {lyrics.synced ? "Synced" : "Plain"} · {SOURCE_LABEL[lyrics.source]}
        </p>
      </div>
      <div
        ref={viewportRef}
        data-testid="lyrics-viewport"
        onScroll={() => {
          if (performance.now() > suppressScrollRef.current) markManualScroll();
        }}
        onWheel={markManualScroll}
        onTouchMove={markManualScroll}
        className="relative min-h-0 flex-1 overflow-y-auto px-4"
      >
        {lyrics.synced ? (
          <div className="flex flex-col items-center gap-1 py-24">
            {lyrics.lines.map((line: LyricLine, index: number) => (
              <button
                key={`${index}-${line.timeMs ?? ""}`}
                type="button"
                ref={(element) => {
                  if (element === null) lineRefs.current.delete(index);
                  else lineRefs.current.set(index, element);
                }}
                data-testid="lyric-line"
                data-time={line.timeMs ?? undefined}
                disabled={line.timeMs === undefined || line.timeMs === null}
                onClick={() => {
                  if (line.timeMs !== undefined && line.timeMs !== null) player.seek(line.timeMs);
                }}
                className="block w-full max-w-md cursor-pointer rounded-[var(--radius-sm)] px-2 py-1.5 text-center text-sm leading-relaxed text-muted-foreground transition-colors hover:text-foreground data-[active]:font-semibold data-[active]:text-foreground"
              >
                {line.text}
              </button>
            ))}
          </div>
        ) : (
          <div className="flex flex-col items-center gap-2 py-6">
            {lyrics.lines.map((line: LyricLine, index: number) => (
              <p
                key={`${index}-${line.text}`}
                className="max-w-md text-center text-sm leading-relaxed whitespace-pre-wrap text-muted-foreground"
              >
                {line.text}
              </p>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

export default LyricsPanel;
