import {
  useEffect,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { ListMusic, MicVocal } from "lucide-react";
import { player } from "../../audio";
import { useLayoutMode } from "../../shell/media";
import { useShellUi } from "../../shell/ui-state";
import { useArtworkTone } from "../../ui/tone";
import { cn } from "../../ui/utils";
import DevicePicker from "../connect/DevicePicker";
import { DjButton } from "../dj/DjButton";
import { EternalButton, RepeatButton, ShuffleButton, ToggleButton } from "./ModeButtons";
import { openNowPlayingView } from "./navigation";
import { ProgressLine } from "./ProgressLine";
import { SeekBar } from "./SeekBar";
import { TrackInfo, useCurrentTrack } from "./TrackInfo";
import { Transport } from "./Transport";
import { VolumeControl } from "./VolumeControl";

const COMPACT_WIDTH_PX = 740;
const SWIPE_THRESHOLD_PX = 48;
const GESTURE_SLOP_PX = 8;
const SLIDE_MS = 180;

interface Gesture {
  id: number;
  startX: number;
  startY: number;
  captured: boolean;
}

function PanelToggle({ name, label, icon }: { name: string; label: string; icon: typeof ListMusic }) {
  const pressed = useShellUi((state) => state.rightPanelOpen && state.activeRightTab === name);
  const toggle = useShellUi((state) => state.toggleRightPanel);
  return (
    <ToggleButton
      data-testid={`deck-${name}`}
      label={label}
      pressed={pressed}
      icon={icon}
      onClick={() => toggle(name)}
    />
  );
}

function useCompact(rootRef: { current: HTMLElement | null }): boolean {
  const phone = useLayoutMode() === "phone";
  const [compact, setCompact] = useState(phone);
  useEffect(() => {
    const root = rootRef.current;
    if (root === null || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) setCompact(entry.contentRect.width < COMPACT_WIDTH_PX);
    });
    observer.observe(root);
    return () => observer.disconnect();
  }, [rootRef]);
  return compact;
}

export default function PlayerBar() {
  const { trackId, track, artworkId } = useCurrentTrack();
  const tone = useArtworkTone(artworkId, track?.title);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const contentRef = useRef<HTMLDivElement | null>(null);
  const gestureRef = useRef<Gesture | null>(null);
  const suppressClickRef = useRef(false);
  const compact = useCompact(rootRef);

  const releaseGesture = (event: ReactPointerEvent<HTMLDivElement>) => {
    const gesture = gestureRef.current;
    gestureRef.current = null;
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

  const cancelGesture = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (gestureRef.current !== null) void slide(event.clientX - gestureRef.current.startX, 0);
    releaseGesture(event);
  };

  const slide = async (from: number, to: number) => {
    const content = contentRef.current;
    if (content === null) return;
    content.style.transform = "";
    await content
      .animate([{ transform: `translateX(${from}px)` }, { transform: `translateX(${to}px)` }], {
        duration: SLIDE_MS,
        easing: "cubic-bezier(0.32, 0.72, 0, 1)",
      })
      .finished.catch(() => undefined);
  };

  const slideToTrack = async (dx: number) => {
    const edge = Math.sign(dx) * (rootRef.current?.clientWidth ?? 0);
    await slide(dx, edge);
    if (dx < 0) player.next();
    else player.previous();
    await slide(-edge, 0);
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
    releaseGesture(event);
    if (!captured) return;
    suppressClickRef.current = true;
    window.setTimeout(() => {
      suppressClickRef.current = false;
    }, 100);
    if (Math.abs(dy) > SWIPE_THRESHOLD_PX && Math.abs(dy) >= Math.abs(dx)) {
      void slide(dx, 0);
      openNowPlayingView();
      return;
    }
    void (Math.abs(dx) > SWIPE_THRESHOLD_PX ? slideToTrack(dx) : slide(dx, 0));
  };

  const onClick = (event: ReactMouseEvent<HTMLDivElement>) => {
    if (suppressClickRef.current) return;
    const target = event.target;
    if (target instanceof HTMLElement && target.closest("button") !== null) return;
    openNowPlayingView();
  };

  if (compact && trackId === null) return <div ref={rootRef} />;

  return (
    <div
      ref={rootRef}
      data-testid="player-bar-component"
      data-compact={compact ? "true" : undefined}
      style={tone}
      className={cn(
        "toned inked @container relative overflow-hidden rounded-xl bg-deck",
        compact ? "h-16 touch-none select-none" : "h-(--player-height)",
      )}
      {...(compact && {
        onPointerDown,
        onPointerMove,
        onPointerUp,
        onPointerCancel: cancelGesture,
        onClick,
        onClickCapture: (event: ReactMouseEvent) => {
          if (!suppressClickRef.current) return;
          event.stopPropagation();
          event.preventDefault();
          suppressClickRef.current = false;
        },
      })}
    >
      {compact ? (
        <>
          <div ref={contentRef} className="flex h-full items-center gap-2 pr-2 pl-2.5">
            <TrackInfo compact onOpen={openNowPlayingView} />
            <Transport showPrevious={false} />
          </div>
          <ProgressLine fallbackDurationMs={track?.durationMs ?? 0} />
        </>
      ) : (
        <div className="grid h-full grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto] items-center gap-4 px-4 @5xl:gap-8">
          <TrackInfo onOpen={openNowPlayingView} />
          <div className="flex min-w-0 items-center gap-4">
            <div className="flex items-center gap-1">
              <ShuffleButton />
              <Transport />
              <RepeatButton />
            </div>
            <SeekBar variant="inline" className="flex-1" track={track} disabled={trackId === null} />
          </div>
          <div className="flex items-center gap-0.5">
            <span className="hidden @4xl:block">
              <PanelToggle name="lyrics" label="Lyrics panel" icon={MicVocal} />
            </span>
            <PanelToggle name="queue" label="Queue panel" icon={ListMusic} />
            <span className="hidden @4xl:block">
              <EternalButton />
            </span>
            <span className="hidden @4xl:block">
              <DjButton />
            </span>
            <DevicePicker />
            <VolumeControl className="ml-1 hidden @6xl:flex" />
          </div>
        </div>
      )}
    </div>
  );
}
