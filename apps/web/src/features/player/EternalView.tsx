import { Infinity as InfinityIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import {
  analysisKey,
  player,
  type EternalBeat,
  type EternalGraph,
  type PreparedTrack,
} from "../../audio";
import { readCachedAnalysis } from "../../audio/eternal/cache";
import { coreVersion } from "../../audio/eternal/wasm";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

type BeatMapMode = "ring" | "timeline";

interface JumpHistory {
  from: number;
  to: number;
  at: number;
}

interface ThemeColors {
  primary: string;
  foreground: string;
  muted: string;
  border: string;
}

const JUMP_LIFETIME_MS = 9000;

function readTheme(): ThemeColors {
  const style = getComputedStyle(document.documentElement);
  return {
    primary: style.getPropertyValue("--primary").trim() || "#5577ff",
    foreground: style.getPropertyValue("--foreground").trim() || "#17171b",
    muted: style.getPropertyValue("--muted-foreground").trim() || "#777780",
    border: style.getPropertyValue("--border").trim() || "#d8d8de",
  };
}

function drawConnection(
  context: CanvasRenderingContext2D,
  mode: BeatMapMode,
  width: number,
  height: number,
  padding: number,
  from: { x: number; y: number },
  to: { x: number; y: number },
): void {
  context.beginPath();
  context.moveTo(from.x, from.y);
  if (mode === "ring") {
    const midX = (from.x + to.x) / 2;
    const midY = (from.y + to.y) / 2;
    const controlX = midX * 0.35 + (width / 2) * 0.65;
    const controlY = midY * 0.35 + (height / 2) * 0.65;
    context.quadraticCurveTo(controlX, controlY, to.x, to.y);
  } else {
    const baseline = height - padding;
    const span = Math.abs(to.x - from.x);
    const lift = (0.18 + 0.72 * Math.sqrt(span / Math.max(1, width))) * (height - padding * 2);
    context.quadraticCurveTo((from.x + to.x) / 2, baseline - lift, to.x, to.y);
  }
  context.stroke();
}

function beatPosition(
  mode: BeatMapMode,
  index: number,
  count: number,
  width: number,
  height: number,
  padding: number,
): { x: number; y: number } {
  const safe = Math.max(0, Math.min(index, count - 1));
  const ratio = count <= 1 ? 0 : safe / (count - 1);
  if (mode === "ring") {
    const radius = Math.max(8, Math.min(width, height) / 2 - padding);
    const angle = -Math.PI / 2 + ratio * Math.PI * 2;
    return {
      x: width / 2 + Math.cos(angle) * radius,
      y: height / 2 + Math.sin(angle) * radius,
    };
  }
  return {
    x: padding + ratio * Math.max(1, width - padding * 2),
    y: height - padding,
  };
}

function drawStaticLayer(
  context: CanvasRenderingContext2D,
  mode: BeatMapMode,
  beats: readonly EternalBeat[],
  graph: EternalGraph,
  width: number,
  height: number,
  theme: ThemeColors,
): void {
  const padding = 18;
  const count = beats.length;
  context.clearRect(0, 0, width, height);
  context.lineCap = "round";
  context.strokeStyle = theme.border;
  context.lineWidth = 1;
  context.globalAlpha = 0.75;
  if (mode === "ring") {
    const radius = Math.max(8, Math.min(width, height) / 2 - padding);
    context.beginPath();
    context.arc(width / 2, height / 2, radius, 0, Math.PI * 2);
    context.stroke();
  } else {
    const baseline = height - padding;
    context.beginPath();
    context.moveTo(padding, baseline);
    context.lineTo(width - padding, baseline);
    context.stroke();
  }

  const tickStep = Math.max(1, Math.ceil(count / 720));
  context.fillStyle = theme.muted;
  context.globalAlpha = 0.45;
  for (let index = 0; index < count; index += tickStep) {
    const point = beatPosition(mode, index, count, width, height, padding);
    if (mode === "ring") {
      const innerX = width / 2 + (point.x - width / 2) * 0.94;
      const innerY = height / 2 + (point.y - height / 2) * 0.94;
      context.beginPath();
      context.moveTo(point.x, point.y);
      context.lineTo(innerX, innerY);
      context.stroke();
    } else {
      context.beginPath();
      context.moveTo(point.x, point.y - 5);
      context.lineTo(point.x, point.y);
      context.stroke();
    }
  }

  context.strokeStyle = theme.muted;
  context.globalAlpha = 0.28;
  context.lineWidth = 1;
  const seen = new Set<string>();
  const total = graph.branches.reduce((sum, branches) => sum + branches.length, 0);
  const sampleEvery = Math.max(1, Math.ceil(total / 4500));
  let counter = 0;
  for (let source = 0; source < graph.branches.length; source += 1) {
    const branches = graph.branches[source];
    if (branches === undefined) continue;
    for (const branch of branches) {
      counter += 1;
      if (counter % sampleEvery !== 0) continue;
      if (source === count - 1 && branch.destination === 0) continue;
      const from = beatPosition(mode, source, count, width, height, padding);
      const to = beatPosition(mode, branch.destination, count, width, height, padding);
      const key = `${Math.round(from.x / 3)}:${Math.round(from.y / 3)}-${Math.round(to.x / 3)}:${Math.round(to.y / 3)}`;
      if (seen.has(key)) continue;
      seen.add(key);
      drawConnection(context, mode, width, height, padding, from, to);
    }
  }
  context.globalAlpha = 1;
}

function BeatMap({ prepared }: { prepared: PreparedTrack }) {
  const playing = usePlayerSelector((state) => state.playing);
  const [mode, setMode] = useState<BeatMapMode>("ring");
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const beatLabelRef = useRef<HTMLSpanElement | null>(null);
  const beats = prepared.analysis.beats;
  const graph = prepared.graph;
  const branchCount = graph.branches.reduce((sum, branches) => sum + branches.length, 0);
  const trackLabel = `Eternal beat map with ${beats.length} beats and ${branchCount} transitions`;

  useEffect(() => {
    const container = containerRef.current;
    const canvas = canvasRef.current;
    if (container === null || canvas === null) return;
    const context = canvas.getContext("2d");
    if (context === null) return;
    const staticCanvas = document.createElement("canvas");
    const staticContext = staticCanvas.getContext("2d");
    if (staticContext === null) return;

    let width = 0;
    let height = 0;
    let dpr = 1;
    let needsStatic = true;
    let frame = 0;
    let theme = readTheme();
    let lastBeat = -1;
    let lastJumpKey = "";
    let lastSignature = "";
    const jumps: JumpHistory[] = [];

    const resize = () => {
      const rect = container.getBoundingClientRect();
      const nextWidth = Math.max(1, Math.round(rect.width));
      const nextHeight = Math.max(1, Math.round(rect.height));
      const nextDpr = Math.min(window.devicePixelRatio || 1, 2);
      if (nextWidth === width && nextHeight === height && nextDpr === dpr) return;
      width = nextWidth;
      height = nextHeight;
      dpr = nextDpr;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      staticCanvas.width = canvas.width;
      staticCanvas.height = canvas.height;
      needsStatic = true;
    };

    const rebuildStatic = () => {
      theme = readTheme();
      staticContext.setTransform(dpr, 0, 0, dpr, 0, 0);
      drawStaticLayer(staticContext, mode, beats, graph, width, height, theme);
    };

    const readBeat = (): number => {
      const rawBeat = player.getState().eternal.beat;
      return rawBeat !== undefined && rawBeat >= 0 && rawBeat < beats.length ? rawBeat : 0;
    };

    const syncJumps = (now: number): string => {
      const lastJump = player.getState().eternal.lastJump;
      const jumpKey = lastJump === undefined ? "" : `${lastJump.from}->${lastJump.to}`;
      if (jumpKey !== lastJumpKey) {
        lastJumpKey = jumpKey;
        if (lastJump !== undefined && lastJump.from !== lastJump.to) {
          jumps.push({ from: lastJump.from, to: lastJump.to, at: now });
        }
      }
      while (jumps.length > 0 && now - (jumps[0]?.at ?? 0) > JUMP_LIFETIME_MS) {
        jumps.shift();
      }
      return jumps.map((jump) => `${jump.from}->${jump.to}`).join(",");
    };

    const drawFrame = (now: number) => {
      context.setTransform(dpr, 0, 0, dpr, 0, 0);
      context.clearRect(0, 0, width, height);
      context.drawImage(staticCanvas, 0, 0, width, height);
      const padding = 18;
      const count = beats.length;
      const state = player.getState();
      const rawBeat = state.eternal.beat;
      const currentBeat =
        rawBeat !== undefined && rawBeat >= 0 && rawBeat < count ? rawBeat : 0;
      const currentPoint = beatPosition(mode, currentBeat, count, width, height, padding);

      const currentBranches = graph.branches[currentBeat] ?? [];
      if (currentBranches.length > 0) {
        context.save();
        context.strokeStyle = theme.primary;
        context.globalAlpha = 0.3;
        context.lineWidth = 1.25;
        for (const branch of currentBranches) {
          if (currentBeat === count - 1 && branch.destination === 0) continue;
          const to = beatPosition(
            mode,
            branch.destination,
            count,
            width,
            height,
            padding,
          );
          drawConnection(context, mode, width, height, padding, currentPoint, to);
        }
        context.restore();
      }

      for (const jump of jumps) {
        const age = Math.max(0, now - jump.at);
        const alpha = Math.max(0, 1 - age / JUMP_LIFETIME_MS);
        const from = beatPosition(mode, jump.from, count, width, height, padding);
        const to = beatPosition(mode, jump.to, count, width, height, padding);
        context.save();
        context.strokeStyle = theme.primary;
        context.fillStyle = theme.primary;
        context.globalAlpha = 0.25 + alpha * 0.75;
        context.lineWidth = 2 + alpha * 2;
        drawConnection(context, mode, width, height, padding, from, to);
        context.beginPath();
        context.arc(to.x, to.y, 3, 0, Math.PI * 2);
        context.fill();
        context.restore();
      }

      context.save();
      context.strokeStyle = theme.primary;
      context.fillStyle = theme.primary;
      if (mode === "timeline") {
        context.globalAlpha = 0.45;
        context.lineWidth = 1;
        context.beginPath();
        context.moveTo(currentPoint.x, padding);
        context.lineTo(currentPoint.x, currentPoint.y);
        context.stroke();
      }
      context.globalAlpha = 0.18;
      context.beginPath();
      context.arc(currentPoint.x, currentPoint.y, 11, 0, Math.PI * 2);
      context.fill();
      context.globalAlpha = 1;
      context.beginPath();
      context.arc(currentPoint.x, currentPoint.y, 4.5, 0, Math.PI * 2);
      context.fill();
      context.strokeStyle = theme.foreground;
      context.globalAlpha = 0.8;
      context.lineWidth = 1.5;
      context.beginPath();
      context.arc(currentPoint.x, currentPoint.y, 6.5, 0, Math.PI * 2);
      context.stroke();
      context.restore();

      if (currentBeat !== lastBeat) {
        lastBeat = currentBeat;
        if (beatLabelRef.current !== null) {
          beatLabelRef.current.textContent = `${currentBeat + 1} / ${count}`;
        }
        canvas.setAttribute(
          "aria-label",
          `${trackLabel}. Current beat ${currentBeat + 1} of ${count}.`,
        );
      }
    };

    const paint = (now: number) => {
      if (needsStatic) {
        needsStatic = false;
        rebuildStatic();
        lastSignature = "";
      }
      const signature = `${readBeat()}|${syncJumps(now)}|${width}x${height}@${dpr}`;
      if (signature !== lastSignature) {
        lastSignature = signature;
        drawFrame(now);
      }
    };

    const tick = (now: number) => {
      frame = 0;
      if (!playing || document.hidden) return;
      paint(now);
      frame = requestAnimationFrame(tick);
    };

    const requestPaint = () => {
      if (frame !== 0 || document.hidden) return;
      if (playing) {
        frame = requestAnimationFrame(tick);
      } else {
        paint(performance.now());
      }
    };

    resize();
    const resizeObserver =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() => {
            resize();
            requestPaint();
          });
    resizeObserver?.observe(container);
    const themeObserver = new MutationObserver(() => {
      needsStatic = true;
      requestPaint();
    });
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    const onVisibilityChange = () => {
      if (document.hidden) {
        cancelAnimationFrame(frame);
        frame = 0;
      } else {
        requestPaint();
      }
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    requestPaint();
    return () => {
      cancelAnimationFrame(frame);
      frame = 0;
      resizeObserver?.disconnect();
      themeObserver.disconnect();
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [beats, graph, mode, trackLabel, playing]);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2">
        <div className="min-w-0">
          <p className="text-sm font-medium">Eternal mix</p>
          <p className="text-xs text-muted-foreground">
            {prepared.analysis.tempo.toFixed(1)} BPM · {beats.length} beats · {branchCount}{" "}
            transitions
          </p>
        </div>
        <div className="flex items-center gap-0.5" role="group" aria-label="Beat map view">
          <Button
            variant={mode === "ring" ? "secondary" : "ghost"}
            size="sm"
            data-testid="eternal-mode-ring"
            aria-pressed={mode === "ring"}
            onClick={() => setMode("ring")}
          >
            Ring
          </Button>
          <Button
            variant={mode === "timeline" ? "secondary" : "ghost"}
            size="sm"
            data-testid="eternal-mode-timeline"
            aria-pressed={mode === "timeline"}
            onClick={() => setMode("timeline")}
          >
            Timeline
          </Button>
        </div>
      </div>
      <div ref={containerRef} className="relative min-h-56 min-w-0 flex-1 overflow-hidden">
        <canvas
          ref={canvasRef}
          data-testid="eternal-canvas"
          role="img"
          aria-label={trackLabel}
          className="block size-full"
        />
        <div className="pointer-events-none absolute inset-x-3 bottom-2 flex items-center justify-between text-[11px] text-muted-foreground tabular">
          <span>
            Beat <span ref={beatLabelRef}>—</span>
          </span>
          <span>{mode === "ring" ? "Ring" : "Timeline"}</span>
        </div>
      </div>
    </div>
  );
}

export function EternalView({ className }: { className?: string }) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const enabled = usePlayerSelector((state) => state.eternal.enabled);
  const status = usePlayerSelector((state) => state.eternal.status);
  const progress = usePlayerSelector((state) => state.eternal.progress ?? 0);
  const track = useTrack(trackId ?? "");
  const contentHash = track?.contentHash;
  const [prepared, setPrepared] = useState<PreparedTrack | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    setPrepared(null);
    setLoadError(null);
    if (contentHash === undefined || !enabled || status !== "ready") return;
    let cancelled = false;
    const load = async () => {
      const version = await coreVersion();
      const key = analysisKey(version);
      const cached = await readCachedAnalysis(`${contentHash}:${key}`);
      if (cancelled) return;
      if (cached !== undefined) {
        setPrepared(cached);
        return;
      }
      for (let attempt = 0; attempt < 8 && !cancelled; attempt += 1) {
        const result = await api.GET("/api/v1/eternal/{contentHash}", {
          params: { path: { contentHash }, query: { key } },
        });
        if (cancelled) return;
        if (result.response.ok && result.data !== undefined) {
          setPrepared(result.data as unknown as PreparedTrack);
          return;
        }
        await new Promise((resolve) => window.setTimeout(resolve, 300));
      }
      if (!cancelled) setLoadError("The analysis for this track could not be loaded.");
    };
    void load().catch(() => {
      if (!cancelled) setLoadError("The analysis for this track could not be loaded.");
    });
    return () => {
      cancelled = true;
    };
  }, [contentHash, enabled, status]);

  if (trackId === null) {
    return (
      <div data-testid="eternal-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<InfinityIcon className="size-5" />}
          title="Eternal mode"
          description="Play a track to start the endless mix."
        />
      </div>
    );
  }
  if (!enabled && status === "off") {
    return (
      <div data-testid="eternal-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<InfinityIcon className="size-5" />}
          title="Eternal mode is off"
          description="Turn it on to loop this track with seamless jumps between similar passages."
          action={
            <Button size="sm" variant="outline" onClick={() => player.setEternal(true)}>
              Turn on eternal mode
            </Button>
          }
        />
      </div>
    );
  }
  if (status === "loading" || status === "analysing") {
    const percent = Math.round(Math.max(0, Math.min(1, progress)) * 100);
    return (
      <div
        data-testid="eternal-panel"
        className={cn("grid h-full place-items-center p-6", className)}
      >
        <div className="w-full max-w-xs space-y-3 text-center">
          {status === "loading" ? <Spinner className="mx-auto" /> : null}
          <p className="text-sm font-medium">
            {status === "analysing" ? "Analysing track" : "Preparing track"}
          </p>
          <div
            role="progressbar"
            aria-label="Eternal analysis progress"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent}
            className="h-1.5 w-full overflow-hidden rounded-full bg-muted"
          >
            <div
              className="h-full origin-left rounded-full bg-primary transition-transform duration-200"
              style={{ transform: `scaleX(${Math.max(0.04, percent / 100)})` }}
            />
          </div>
          <p className="text-xs text-muted-foreground tabular">{percent}%</p>
        </div>
      </div>
    );
  }
  if (status === "unavailable") {
    return (
      <div data-testid="eternal-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<InfinityIcon className="size-5" />}
          title="Eternal mode is unavailable"
          description="Tracks over 15 minutes and some files cannot be looped endlessly."
        />
      </div>
    );
  }
  if (prepared === null) {
    return (
      <div
        data-testid="eternal-panel"
        className={cn("grid h-full place-items-center p-6", className)}
      >
        {loadError === null ? (
          <div className="flex flex-col items-center gap-2 text-center">
            <Spinner />
            <p className="text-xs text-muted-foreground">Loading beat map…</p>
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{loadError}</p>
        )}
      </div>
    );
  }
  if (prepared.analysis.beats.length === 0) {
    return (
      <div data-testid="eternal-panel" className={cn("h-full p-3", className)}>
        <EmptyState
          icon={<InfinityIcon className="size-5" />}
          title="No beats found"
          description="This track has no detectable beat to loop."
        />
      </div>
    );
  }
  return (
    <div data-testid="eternal-panel" className={cn("h-full min-h-0", className)}>
      <BeatMap prepared={prepared} />
    </div>
  );
}

export default EternalView;
