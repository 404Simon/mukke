import { MicVocal } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import type { components } from "../../api/types";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { usePlayerSelector } from "./player-hooks";
import { findActiveLine } from "./player-utils";
import { usePositionPaint } from "./position-paint";

type Lyrics = components["schemas"]["Lyrics"];
type LyricLine = components["schemas"]["LyricLine"];

type LyricsState =
  | { status: "empty" }
  | { status: "loading" }
  | { status: "none" }
  | { status: "error" }
  | { status: "ready"; lyrics: Lyrics };

const SOURCE_LABEL: Record<Lyrics["source"], string> = {
  sidecar: "the .lrc file",
  embedded: "the audio file",
  lrclib: "lrclib",
};

const MESSAGES: Record<Exclude<LyricsState["status"], "ready">, [string, string]> = {
  empty: ["No track playing", "Play a track to see its lyrics here."],
  loading: ["Loading", ""],
  none: ["No lyrics", "This track has no lyrics."],
  error: ["Couldn't load lyrics", "Try again when the connection is back."],
};

function LyricsPanel() {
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

  const scrollToActiveLine = useCallback(() => {
    const active = lineRefs.current.get(lastActiveRef.current);
    const viewport = viewportRef.current;
    if (active === undefined || viewport === null) return;
    const top = active.offsetTop - viewport.clientHeight * 0.4 + active.clientHeight / 2;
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
  }, []);

  const updateActive = useCallback((positionMs: number) => {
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
  }, [syncedLines, scrollToActiveLine]);
  const paint = useCallback(() => updateActive(player.position().positionMs), [updateActive]);
  usePositionPaint(playing, trackId, paint);

  const markManualScroll = () => {
    if (manualRef.current) return;
    manualRef.current = true;
    setManualScrolled(true);
  };

  if (state.status !== "ready") {
    const [title, description] = MESSAGES[state.status];
    return (
      <div data-testid="lyrics-panel" className="grid h-full place-items-center">
        {state.status === "loading" ? (
          <Spinner />
        ) : (
          <EmptyState icon={<MicVocal />} title={title} description={description} />
        )}
      </div>
    );
  }

  const { lines, synced, source } = state.lyrics;
  return (
    <div data-testid="lyrics-panel" className="@container relative h-full min-h-0">
      <div
        ref={viewportRef}
        data-testid="lyrics-viewport"
        onScroll={() => {
          if (performance.now() > suppressScrollUntilRef.current) markManualScroll();
        }}
        onWheel={markManualScroll}
        onTouchMove={markManualScroll}
        className="no-scrollbar relative h-full overflow-y-auto overscroll-contain px-5 text-xl leading-tight font-bold [mask-image:linear-gradient(transparent,black_12%,black_88%,transparent)] @md:text-3xl @3xl:text-4xl"
      >
        <div className={synced ? "py-[40cqh]" : "py-16"}>
          {lines.map((line: LyricLine, index: number) =>
            synced ? (
              <button
                key={index}
                type="button"
                ref={(element) => {
                  if (element === null) lineRefs.current.delete(index);
                  else lineRefs.current.set(index, element);
                }}
                data-testid="lyric-line"
                disabled={line.timeMs === undefined || line.timeMs === null}
                onClick={() => {
                  if (line.timeMs === undefined || line.timeMs === null) return;
                  player.seek(line.timeMs);
                  updateActive(line.timeMs);
                }}
                className="block w-full origin-left cursor-pointer py-[0.45em] text-left text-foreground/50 transition-[color,scale] duration-300 ease-(--ease-out) hover:text-foreground/80 data-[active]:scale-[1.04] data-[active]:text-foreground"
              >
                {line.text}
              </button>
            ) : (
              <p key={index} className="min-h-[1em] py-[0.3em] whitespace-pre-wrap">
                {line.text}
              </p>
            ),
          )}
          <p className="pt-8 text-sm font-medium text-foreground/75">Lyrics from {SOURCE_LABEL[source]}</p>
        </div>
      </div>
      {manualScrolled && synced && (
        <div className="pointer-events-none absolute inset-x-0 bottom-4 flex justify-center">
          <Button
            size="sm"
            variant="secondary"
            className="pointer-events-auto shadow-lg"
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
  );
}

export default LyricsPanel;
