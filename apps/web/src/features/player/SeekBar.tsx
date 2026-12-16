import { useEffect, useRef, type KeyboardEvent, type PointerEvent } from "react";
import { player } from "../../audio";
import { usePlayerSelector } from "./player-hooks";
import { formatTime } from "./player-utils";

const KEY_STEP_MS = 5000;
const PAGE_STEP_MS = 10_000;

function clampRatio(value: number): number {
  return Math.max(0, Math.min(1, value));
}

function ratioFromPointer(element: HTMLElement, clientX: number): number {
  const rect = element.getBoundingClientRect();
  if (rect.width <= 0) return 0;
  return clampRatio((clientX - rect.left) / rect.width);
}

const positionPainters = new Set<() => void>();
let positionFrame = 0;

function runPositionPainters() {
  positionFrame = 0;
  for (const painter of Array.from(positionPainters)) painter();
  if (positionPainters.size > 0) {
    positionFrame = requestAnimationFrame(runPositionPainters);
  }
}

function subscribePositionPaint(painter: () => void): () => void {
  positionPainters.add(painter);
  if (positionFrame === 0) {
    positionFrame = requestAnimationFrame(runPositionPainters);
  }
  return () => {
    positionPainters.delete(painter);
    if (positionPainters.size === 0 && positionFrame !== 0) {
      cancelAnimationFrame(positionFrame);
      positionFrame = 0;
    }
  };
}

// Paused: paint once synchronously, no rAF loop.
export function usePositionPaint(
  playing: boolean,
  paint: () => void,
  deps: readonly unknown[] = [],
): void {
  const paintRef = useRef(paint);
  paintRef.current = paint;
  useEffect(() => {
    if (!playing) {
      paintRef.current();
      return;
    }
    return subscribePositionPaint(() => paintRef.current());
  }, [playing, ...deps]);
}

export function SeekBar({
  fallbackDurationMs,
  disabled = false,
  className,
}: {
  fallbackDurationMs: number;
  disabled?: boolean;
  className?: string;
}) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const trackRef = useRef<HTMLDivElement | null>(null);
  const fillRef = useRef<HTMLDivElement | null>(null);
  const thumbRef = useRef<HTMLDivElement | null>(null);
  const bubbleRef = useRef<HTMLDivElement | null>(null);
  const currentRef = useRef<HTMLSpanElement | null>(null);
  const durationRef = useRef<HTMLSpanElement | null>(null);
  const widthRef = useRef(0);
  const durationMsRef = useRef(fallbackDurationMs);
  const previewRef = useRef<number | null>(null);
  const draggingRef = useRef<number | null>(null);
  const lastSecondRef = useRef(-1);
  const lastDurationSecondRef = useRef(-1);
  const lastRatioRef = useRef(-1);
  const seenTrackRef = useRef<string | null>(null);
  const paintRef = useRef<() => void>(() => undefined);

  useEffect(() => {
    durationMsRef.current = fallbackDurationMs;
  }, [fallbackDurationMs]);

  useEffect(() => {
    const track = trackRef.current;
    if (track === null) return;
    const measure = () => {
      widthRef.current = track.getBoundingClientRect().width;
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(track);
    return () => observer.disconnect();
  }, []);

  const paint = () => {
    if (seenTrackRef.current !== trackId) {
      seenTrackRef.current = trackId;
      lastSecondRef.current = -1;
      lastDurationSecondRef.current = -1;
      lastRatioRef.current = -1;
    }
    const measured = player.position();
    const durationMs = measured.durationMs > 0 ? measured.durationMs : durationMsRef.current;
    const positionMs =
      previewRef.current === null ? measured.positionMs : previewRef.current * durationMs;
    const ratio = durationMs > 0 ? clampRatio(positionMs / durationMs) : 0;
    const dragging = draggingRef.current !== null;
    if (ratio !== lastRatioRef.current) {
      lastRatioRef.current = ratio;
      if (fillRef.current !== null) {
        fillRef.current.style.transform = `scaleX(${ratio})`;
      }
      if (thumbRef.current !== null) {
        thumbRef.current.style.transform = `translateX(${ratio * widthRef.current}px) translateY(-50%)`;
      }
      if (bubbleRef.current !== null) {
        bubbleRef.current.style.transform = `translateX(${ratio * widthRef.current}px) translateX(-50%) translateY(-50%) translateY(-14px)`;
        if (dragging) bubbleRef.current.textContent = formatTime(positionMs);
      }
    }
    if (thumbRef.current !== null) {
      thumbRef.current.style.opacity = dragging ? "1" : "";
    }
    if (bubbleRef.current !== null) {
      bubbleRef.current.style.opacity = dragging ? "1" : "";
    }
    const root = rootRef.current;
    const second = Math.max(0, Math.floor(positionMs / 1000));
    if (second !== lastSecondRef.current) {
      lastSecondRef.current = second;
      if (currentRef.current !== null) {
        currentRef.current.textContent = formatTime(positionMs);
      }
      if (root !== null) {
        root.setAttribute("aria-valuenow", String(second));
        root.setAttribute(
          "aria-valuetext",
          `${formatTime(positionMs)} of ${formatTime(durationMs)}`,
        );
      }
    }
    const durationSecond = Math.max(0, Math.floor(durationMs / 1000));
    if (durationSecond !== lastDurationSecondRef.current) {
      lastDurationSecondRef.current = durationSecond;
      if (durationRef.current !== null) {
        durationRef.current.textContent = formatTime(durationMs);
      }
      if (root !== null) {
        root.setAttribute("aria-valuemax", String(durationSecond));
      }
    }
  };
  paintRef.current = paint;
  usePositionPaint(playing, paint, [trackId]);

  const updatePreview = (clientX: number) => {
    const root = rootRef.current;
    if (root === null) return;
    previewRef.current = ratioFromPointer(root, clientX);
    paintRef.current();
  };

  const finishDrag = (clientX: number | null) => {
    if (draggingRef.current === null) return;
    const pointerId = draggingRef.current;
    draggingRef.current = null;
    if (rootRef.current?.hasPointerCapture(pointerId) === true) {
      rootRef.current.releasePointerCapture(pointerId);
    }
    if (clientX !== null) updatePreview(clientX);
    const ratio = previewRef.current;
    previewRef.current = null;
    if (ratio !== null) {
      const measured = player.position().durationMs;
      const durationMs = measured > 0 ? measured : durationMsRef.current;
      player.seek(ratio * durationMs);
    }
    paintRef.current();
  };

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (disabled || event.button !== 0) return;
    event.preventDefault();
    draggingRef.current = event.pointerId;
    rootRef.current?.setPointerCapture(event.pointerId);
    updatePreview(event.clientX);
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (draggingRef.current !== event.pointerId) return;
    updatePreview(event.clientX);
  };

  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    if (draggingRef.current !== event.pointerId) return;
    finishDrag(event.clientX);
  };

  const onPointerCancel = () => {
    if (draggingRef.current === null) return;
    const pointerId = draggingRef.current;
    draggingRef.current = null;
    previewRef.current = null;
    if (rootRef.current?.hasPointerCapture(pointerId) === true) {
      rootRef.current.releasePointerCapture(pointerId);
    }
    paintRef.current();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const durationMs =
      player.position().durationMs > 0 ? player.position().durationMs : durationMsRef.current;
    const current = player.position().positionMs;
    let target: number | null = null;
    const step = event.shiftKey ? 1000 : KEY_STEP_MS;
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") target = current - step;
    else if (event.key === "ArrowRight" || event.key === "ArrowUp") target = current + step;
    else if (event.key === "PageDown") target = current - PAGE_STEP_MS;
    else if (event.key === "PageUp") target = current + PAGE_STEP_MS;
    else if (event.key === "Home") target = 0;
    else if (event.key === "End") target = durationMs;
    if (target === null) return;
    event.preventDefault();
    player.seek(Math.max(0, Math.min(durationMs, target)));
  };

  return (
    <div className={className}>
      <div
        ref={rootRef}
        data-testid="player-seek"
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label="Seek"
        aria-valuemin={0}
        aria-valuemax={Math.max(0, Math.round(fallbackDurationMs / 1000))}
        aria-valuenow={0}
        aria-valuetext="0:00 of 0:00"
        aria-disabled={disabled || undefined}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onKeyDown={onKeyDown}
        className={
          disabled
            ? "group relative flex h-(--hit) w-full cursor-default items-center opacity-64"
            : "group relative flex h-(--hit) w-full cursor-pointer touch-none items-center"
        }
      >
        <div
          ref={trackRef}
          className="relative h-1 w-full overflow-visible rounded-full bg-muted"
        >
          <div
            ref={fillRef}
            className="pointer-events-none absolute inset-0 origin-left rounded-full bg-foreground/70"
            style={{ transform: "scaleX(0)" }}
          />
          <div
            ref={bubbleRef}
            aria-hidden="true"
            className="pointer-events-none absolute top-1/2 left-0 rounded bg-foreground px-1.5 py-0.5 text-[11px] whitespace-nowrap text-background opacity-0 tabular shadow-xs"
            style={{
              transform:
                "translateX(0px) translateX(-50%) translateY(-50%) translateY(-14px)",
            }}
          >
            0:00
          </div>
          <div
            ref={thumbRef}
            className="pointer-events-none absolute top-1/2 left-0 size-3 rounded-full bg-foreground opacity-0 shadow-xs group-hover:opacity-100 group-focus-visible:opacity-100 [@media(pointer:coarse)]:size-(--icon) [@media(pointer:coarse)]:opacity-100"
            style={{ transform: "translateX(0px) translateY(-50%)" }}
          />
        </div>
      </div>
      <div className="flex items-center justify-between text-[11px] text-muted-foreground tabular">
        <span ref={currentRef}>0:00</span>
        <span ref={durationRef}>{formatTime(fallbackDurationMs)}</span>
      </div>
    </div>
  );
}
