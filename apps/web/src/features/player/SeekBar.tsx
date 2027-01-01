import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import type { Track } from "../../api/types";
import { player } from "../../audio";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";
import { formatTime } from "./player-utils";
import { usePositionPaint } from "./position-paint";
import { useWaveform, waveformMask } from "./waveform";

const KEY_STEP_MS = 5000;
const FINE_KEY_STEP_MS = 1000;
const PAGE_STEP_MS = 10_000;

const BAR = { inline: 2, stacked: 3 } as const;

interface Painted {
  trackId: string | null;
  ratio: number;
  second: number;
  duration: number;
}

const NOTHING_PAINTED: Painted = { trackId: null, ratio: -1, second: -1, duration: -1 };

function clampRatio(value: number): number {
  return Math.max(0, Math.min(1, value));
}

export function SeekBar({
  track,
  disabled = false,
  variant,
  className,
}: {
  track: Track | undefined;
  disabled?: boolean;
  variant: "inline" | "stacked";
  className?: string;
}) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const peaks = useWaveform(track);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const fillRef = useRef<HTMLDivElement | null>(null);
  const bubbleRef = useRef<HTMLDivElement | null>(null);
  const currentRef = useRef<HTMLSpanElement | null>(null);
  const durationRef = useRef<HTMLSpanElement | null>(null);
  const previewRef = useRef<number | null>(null);
  const pointerRef = useRef<number | null>(null);
  const paintedRef = useRef<Painted>(NOTHING_PAINTED);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const fallbackDurationMs = track?.durationMs ?? 0;

  useEffect(() => {
    const root = rootRef.current;
    if (root === null || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      setSize({ width: Math.round(root.clientWidth), height: Math.round(root.clientHeight) });
    });
    observer.observe(root);
    return () => observer.disconnect();
  }, []);

  const maskImage = useMemo(
    () => waveformMask(peaks, size.width, size.height, BAR[variant], BAR[variant] - 0.5),
    [peaks, size, variant],
  );

  const durationOf = useCallback(() => {
    const { durationMs } = player.position();
    return durationMs > 0 ? durationMs : fallbackDurationMs;
  }, [fallbackDurationMs]);

  const paint = useCallback(() => {
    const painted =
      paintedRef.current.trackId === trackId ? paintedRef.current : { ...NOTHING_PAINTED, trackId };
    paintedRef.current = painted;
    const durationMs = durationOf();
    const preview = previewRef.current;
    const positionMs = preview === null ? player.position().positionMs : preview * durationMs;
    const ratio = durationMs > 0 ? clampRatio(positionMs / durationMs) : 0;
    const second = Math.max(0, Math.floor(positionMs / 1000));
    const duration = Math.max(0, Math.floor(durationMs / 1000));
    if (ratio !== painted.ratio) {
      painted.ratio = ratio;
      if (fillRef.current !== null) fillRef.current.style.transform = `scaleX(${ratio})`;
    }
    if (bubbleRef.current !== null) {
      bubbleRef.current.style.opacity = preview === null ? "" : "1";
      if (preview !== null) {
        bubbleRef.current.style.transform = `translateX(${ratio * size.width}px) translateX(-50%)`;
        bubbleRef.current.textContent = formatTime(positionMs);
      }
    }
    if (second === painted.second && duration === painted.duration) return;
    painted.second = second;
    painted.duration = duration;
    if (currentRef.current !== null) currentRef.current.textContent = formatTime(positionMs);
    if (durationRef.current !== null) durationRef.current.textContent = formatTime(durationMs);
    const root = rootRef.current;
    root?.setAttribute("aria-valuenow", String(second));
    root?.setAttribute("aria-valuemax", String(duration));
    root?.setAttribute("aria-valuetext", `${formatTime(positionMs)} of ${formatTime(durationMs)}`);
  }, [trackId, durationOf, size.width]);
  usePositionPaint(playing, trackId, paint);

  const preview = (clientX: number) => {
    const rect = rootRef.current?.getBoundingClientRect();
    if (rect === undefined || rect.width <= 0) return;
    previewRef.current = clampRatio((clientX - rect.left) / rect.width);
    paint();
  };

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (disabled || event.button !== 0) return;
    event.preventDefault();
    pointerRef.current = event.pointerId;
    event.currentTarget.setPointerCapture(event.pointerId);
    preview(event.clientX);
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (pointerRef.current === event.pointerId) preview(event.clientX);
  };

  const finish = (event: PointerEvent<HTMLDivElement>, commit: boolean) => {
    if (pointerRef.current !== event.pointerId) return;
    pointerRef.current = null;
    if (commit) {
      preview(event.clientX);
      player.seek((previewRef.current ?? 0) * durationOf());
    }
    previewRef.current = null;
    paint();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const durationMs = durationOf();
    const current = player.position().positionMs;
    const step = event.shiftKey ? FINE_KEY_STEP_MS : KEY_STEP_MS;
    const targets: Record<string, number> = {
      ArrowLeft: current - step,
      ArrowDown: current - step,
      ArrowRight: current + step,
      ArrowUp: current + step,
      PageDown: current - PAGE_STEP_MS,
      PageUp: current + PAGE_STEP_MS,
      Home: 0,
      End: durationMs,
    };
    const target = targets[event.key];
    if (target === undefined) return;
    event.preventDefault();
    player.seek(Math.max(0, Math.min(durationMs, target)));
  };

  const stacked = variant === "stacked";
  const timeClass = "text-sm text-foreground/80 tabular";
  return (
    <div
      className={cn(
        stacked
          ? "grid grid-cols-2 gap-y-1 [&>[role=slider]]:col-span-2 [&>[role=slider]]:row-start-1"
          : "flex items-center gap-3",
        className,
      )}
    >
      <span ref={currentRef} className={cn(timeClass, !stacked && "w-10 text-right")}>
        0:00
      </span>
      <div
        ref={rootRef}
        data-testid="player-seek"
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label="Seek"
        aria-valuemin={0}
        aria-valuemax={Math.round(fallbackDurationMs / 1000)}
        aria-valuenow={0}
        aria-valuetext="0:00 of 0:00"
        aria-disabled={disabled || undefined}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={(event) => finish(event, true)}
        onPointerCancel={(event) => finish(event, false)}
        onKeyDown={onKeyDown}
        className={cn(
          "relative min-w-0 flex-1 rounded-sm",
          stacked ? "h-16 [@media(height<30rem)]:h-9" : "h-10",
          disabled ? "opacity-50" : "cursor-pointer touch-none",
        )}
      >
        <div
          aria-hidden="true"
          className="absolute inset-0 bg-foreground/30 [mask-size:100%_100%]"
          style={{ maskImage }}
        >
          <div
            ref={fillRef}
            className="absolute inset-0 origin-left bg-primary"
            style={{ transform: "scaleX(0)" }}
          />
        </div>
        <div
          ref={bubbleRef}
          aria-hidden="true"
          className="pointer-events-none absolute bottom-full left-0 mb-1 rounded-full bg-foreground px-2.5 py-1 text-xs font-semibold text-background opacity-0 tabular"
        />
      </div>
      <span ref={durationRef} className={cn(timeClass, stacked ? "text-right" : "w-10")}>
        {formatTime(fallbackDurationMs)}
      </span>
    </div>
  );
}
