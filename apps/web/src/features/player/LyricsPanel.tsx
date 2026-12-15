import { MicVocal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import type { components } from "../../api/types";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";
import { findActiveLine } from "./player-utils";
import { usePositionPaint } from "./SeekBar";

type Lyrics = components["schemas"]["Lyrics"];
type LyricLine = components["schemas"]["LyricLine"];

type LyricsState =
  | { status: "empty" }
  | { status: "loading" }
  | { status: "none" }
  | { status: "error" }
  | { status: "ready"; lyrics: Lyrics };

const SOURCE_LABEL: Record<Lyrics["source"], string> = {
  sidecar: "Sidecar",
  embedded: "Embedded",
  lrclib: "lrclib",
};

export function LyricsPanel({ className }: { className?: string }) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const [state, setState] = useState<LyricsState>({ status: "empty" });
  const [manualScrolled, setManualScrolled] = useState(false);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const lineRefs = useRef(new Map<number, HTMLButtonElement>());
  const manualRef = useRef(false);
  const suppressScrollUntilRef = useRef(0);
  const lastActiveRef = useRef(-1);

  useEffect(() => {
    if (trackId === null) {
      setState({ status: "empty" });
      return;
    }
    let cancelled = false;
    setState({ status: "loading" });
    lineRefs.current.clear();
    lastActiveRef.current = -1;
    manualRef.current = false;
    setManualScrolled(false);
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

  const scrollToActiveLine = () => {
    const active = lineRefs.current.get(lastActiveRef.current);
    const viewport = viewportRef.current;
    if (active === undefined || viewport === null) return;
    const top = active.offsetTop - viewport.clientHeight / 2 + active.clientHeight / 2;
    suppressScrollUntilRef.current = performance.now() + 800;
    const reducedMotion =
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    try {
      viewport.scrollTo({
        top: Math.max(0, top),
        behavior: reducedMotion ? "auto" : "smooth",
      });
    } catch {
      // No scrollTo in this environment.
    }
  };

  const updateActive = (positionMs: number) => {
    if (syncedLines === null) return;
    const next = findActiveLine(syncedLines, positionMs, lastActiveRef.current);
    if (next === lastActiveRef.current) return;
    const previous = lineRefs.current.get(lastActiveRef.current);
    previous?.removeAttribute("data-active");
    previous?.removeAttribute("aria-current");
    const active = lineRefs.current.get(next);
    active?.setAttribute("data-active", "");
    active?.setAttribute("aria-current", "true");
    lastActiveRef.current = next;
    if (!manualRef.current) scrollToActiveLine();
  };

  usePositionPaint(
    playing,
    () => {
      updateActive(player.position().positionMs);
    },
    [syncedLines, trackId],
  );

  const markManualScroll = () => {
    if (manualRef.current) return;
    manualRef.current = true;
    setManualScrolled(true);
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
      <div className="relative min-h-0 flex-1">
        <div
          ref={viewportRef}
          data-testid="lyrics-viewport"
          onScroll={() => {
            if (performance.now() > suppressScrollUntilRef.current) markManualScroll();
          }}
          onWheel={markManualScroll}
          onTouchMove={markManualScroll}
          className="absolute inset-0 overflow-y-auto px-4"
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
                  if (line.timeMs !== undefined && line.timeMs !== null) {
                    player.seek(line.timeMs);
                    updateActive(line.timeMs);
                  }
                }}
                className="block min-h-(--control-h) w-full max-w-md cursor-pointer rounded-[var(--radius-sm)] px-2 py-2 text-center text-sm leading-relaxed text-muted-foreground hover:text-foreground data-[active]:font-semibold data-[active]:text-foreground"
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
        {manualScrolled && lyrics.synced && (
          <div className="pointer-events-none absolute inset-x-0 bottom-3 flex justify-center">
            <Button
              size="sm"
              variant="secondary"
              className="pointer-events-auto shadow-md"
              onClick={() => {
                manualRef.current = false;
                setManualScrolled(false);
                scrollToActiveLine();
              }}
            >
              Back to current line
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}

export default LyricsPanel;
