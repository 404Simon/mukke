import { useRouter } from "@tanstack/react-router";
import {
  useEffect,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { player } from "../../audio";
import { useTrack } from "../../data/store";
import { activateScope } from "../../shell/registry";
import { ModeButtons } from "./ModeButtons";
import { setOpenNowPlaying, transitionNavigate } from "./navigation";
import { ProgressLine } from "./ProgressLine";
import { useDocumentTitle, usePlayerSelector } from "./player-hooks";
import { SeekBar } from "./SeekBar";
import { TrackInfo } from "./TrackInfo";
import { Transport } from "./Transport";
import { VolumeControl } from "./VolumeControl";

const COMPACT_WIDTH_PX = 640;
const SWIPE_THRESHOLD_PX = 48;
const GESTURE_SLOP_PX = 8;

interface Gesture {
  id: number;
  startX: number;
  startY: number;
  captured: boolean;
}

export default function PlayerBar() {
  const router = useRouter();
  useDocumentTitle();
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const rootRef = useRef<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLDivElement | null>(null);
  const gestureRef = useRef<Gesture | null>(null);
  const suppressClickRef = useRef(false);
  const [compact, setCompact] = useState(false);

  useEffect(() => {
    const releaseScope = activateScope("player");
    const releaseNavigation = setOpenNowPlaying(() => {
      transitionNavigate(() => router.history.push("/now-playing"));
    });
    return () => {
      releaseNavigation();
      releaseScope();
    };
  }, [router]);

  useEffect(() => {
    const root = rootRef.current;
    if (root === null) return;
    let frame = 0;
    let pendingWidth = -1;
    const measure = (width: number) => {
      pendingWidth = width;
      if (frame !== 0) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (pendingWidth < 0) return;
        const next = pendingWidth < COMPACT_WIDTH_PX;
        pendingWidth = -1;
        setCompact((previous) => (previous === next ? previous : next));
      });
    };
    measure(root.getBoundingClientRect().width);
    if (typeof ResizeObserver === "undefined") {
      return () => cancelAnimationFrame(frame);
    }
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width;
      if (width !== undefined) measure(width);
    });
    observer.observe(root);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [compact]);

  const openNowPlaying = () => {
    transitionNavigate(() => router.history.push("/now-playing"));
  };

  const clearGesture = (event: ReactPointerEvent<HTMLDivElement>) => {
    const gesture = gestureRef.current;
    gestureRef.current = null;
    if (contentRef.current !== null) contentRef.current.style.transform = "";
    if (gesture !== null && gesture.captured) {
      try {
        if (event.currentTarget.hasPointerCapture(gesture.id)) {
          event.currentTarget.releasePointerCapture(gesture.id);
        }
      } catch {
        // Capture may already be released.
      }
    }
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    gestureRef.current = {
      id: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      captured: false,
    };
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const gesture = gestureRef.current;
    if (gesture === null || gesture.id !== event.pointerId) return;
    const dx = event.clientX - gesture.startX;
    const dy = event.clientY - gesture.startY;
    if (!gesture.captured) {
      if (Math.max(Math.abs(dx), Math.abs(dy)) <= GESTURE_SLOP_PX) return;
      try {
        event.currentTarget.setPointerCapture(event.pointerId);
        gesture.captured = true;
      } catch {
        return;
      }
    }
    if (contentRef.current !== null) {
      contentRef.current.style.transform = `translateX(${dx}px)`;
    }
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    const gesture = gestureRef.current;
    if (gesture === null || gesture.id !== event.pointerId) return;
    const dx = event.clientX - gesture.startX;
    const dy = event.clientY - gesture.startY;
    const captured = gesture.captured;
    clearGesture(event);
    if (!captured) return;
    suppressClickRef.current = true;
    window.setTimeout(() => {
      suppressClickRef.current = false;
    }, 100);
    if (Math.abs(dy) > SWIPE_THRESHOLD_PX && Math.abs(dy) >= Math.abs(dx)) {
      openNowPlaying();
      return;
    }
    if (Math.abs(dx) > SWIPE_THRESHOLD_PX && Math.abs(dx) > Math.abs(dy)) {
      if (dx < 0) player.next();
      else player.previous();
    }
  };

  const onClick = (event: ReactMouseEvent<HTMLDivElement>) => {
    if (suppressClickRef.current) return;
    const target = event.target;
    if (target instanceof HTMLElement && target.closest("button") !== null) return;
    openNowPlaying();
  };

  if (!compact) {
    return (
      <div
        ref={rootRef}
        data-testid="player-bar-component"
        className="order-first grid h-full min-w-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto] items-center gap-2 px-3"
      >
        <TrackInfo onOpen={openNowPlaying} />
        <div className="flex min-w-0 flex-col items-center justify-center">
          <SeekBar
            className="w-full max-w-2xl"
            fallbackDurationMs={track?.durationMs ?? 0}
            disabled={trackId === null}
          />
          <div className="-mt-3 flex items-center gap-1">
            <Transport size="md" />
          </div>
        </div>
        <div className="flex min-w-0 items-center justify-end gap-0.5">
          <ModeButtons />
          <VolumeControl className="ml-1 hidden lg:flex" />
        </div>
      </div>
    );
  }

  return (
    <div
      ref={rootRef}
      data-testid="player-bar-component"
      data-compact="true"
      className="relative order-first h-full min-w-0 flex-1 touch-none select-none"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={(event) => clearGesture(event)}
      onClickCapture={(event) => {
        if (!suppressClickRef.current) return;
        event.stopPropagation();
        event.preventDefault();
        suppressClickRef.current = false;
      }}
      onClick={onClick}
    >
      <ProgressLine fallbackDurationMs={track?.durationMs ?? 0} />
      <div ref={contentRef} className="flex h-full items-center gap-2 px-3 will-change-transform">
        <TrackInfo compact onOpen={openNowPlaying} />
        <Transport size="md" showPrevious={false} />
      </div>
    </div>
  );
}
