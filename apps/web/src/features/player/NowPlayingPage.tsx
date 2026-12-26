import { useRouter } from "@tanstack/react-router";
import { AudioLines, ChevronDown, Disc3, ListMusic, MicVocal, Waypoints, type LucideIcon } from "lucide-react";
import { useRef, useState, type ComponentType, type RefObject } from "react";
import { useLayoutMode, useMediaQuery } from "../../shell/media";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { pillClass, pillGroupClass } from "../../ui/tabs";
import { useArtworkTone } from "../../ui/tone";
import { cn } from "../../ui/utils";
import DevicePicker from "../connect/DevicePicker";
import { DjButton } from "../dj/DjButton";
import { Cover } from "../playlists/Cover";
import { EternalButton, RepeatButton, ShuffleButton } from "./ModeButtons";
import { NowPlayingTitle } from "./NowPlayingTitle";
import { PhoneNowPlaying } from "./PhoneNowPlaying";
import { useSimilarityAvailable } from "../library/similar";
import { DjTab, EternalTab, LyricsTab, QueueTab, SimilarTab } from "./panels";
import { SeekBar } from "./SeekBar";
import { useCurrentTrack } from "./TrackInfo";
import { Transport } from "./Transport";
import { VolumeControl } from "./VolumeControl";

type NowPlayingTab = "lyrics" | "queue" | "dj" | "similar" | "eternal";

const TAB_KEY = "mukke-now-playing-tab";

const TABS: Record<NowPlayingTab, { title: string; icon: LucideIcon; component: ComponentType }> = {
  lyrics: { title: "Lyrics", icon: MicVocal, component: LyricsTab },
  queue: { title: "Queue", icon: ListMusic, component: QueueTab },
  dj: { title: "Auto DJ", icon: Disc3, component: DjTab },
  similar: { title: "Similar", icon: AudioLines, component: SimilarTab },
  eternal: { title: "Beat map", icon: Waypoints, component: EternalTab },
};

const TAB_NAMES = Object.keys(TABS) as NowPlayingTab[];

function storedTab(): NowPlayingTab {
  try {
    return TAB_NAMES.find((name) => name === localStorage.getItem(TAB_KEY)) ?? "lyrics";
  } catch {
    return "lyrics";
  }
}

function Backdrop({ artworkId }: { artworkId: string | null | undefined }) {
  if (!artworkId) return null;
  return (
    <div aria-hidden="true" className="absolute inset-0 overflow-hidden">
      <img
        alt=""
        src={`/api/v1/media/artwork/${artworkId}?size=96`}
        className="size-full scale-150 object-cover opacity-55 blur-[4rem] saturate-150"
      />
      <div className="absolute inset-0 bg-background/45" />
    </div>
  );
}

export function NowPlayingPage({
  onClose,
  sheetRef,
}: {
  onClose: () => void;
  sheetRef?: RefObject<HTMLDivElement | null>;
}) {
  const router = useRouter();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const phone = useLayoutMode() === "phone";
  const tall = useMediaQuery("(max-aspect-ratio: 5/6)");
  const { trackId, track, artworkId } = useCurrentTrack();
  const tone = useArtworkTone(artworkId, track?.title);
  return (
    <div
      ref={rootRef}
      data-testid="now-playing"
      style={tone}
      className="toned inked relative h-full overflow-hidden bg-background transition-transform duration-(--move) ease-(--ease-out)"
    >
      <Backdrop artworkId={artworkId} />
      {trackId === null ? (
        <div className="relative grid h-full place-items-center">
          <EmptyState
            title="Nothing playing"
            description="Choose an album, playlist or track to start listening."
            action={<Button onClick={() => router.history.push("/albums")}>Browse albums</Button>}
          />
        </div>
      ) : phone || tall ? (
        <PhoneNowPlaying sheetRef={sheetRef ?? rootRef} onClose={onClose} />
      ) : (
        <WideNowPlaying onClose={onClose} />
      )}
    </div>
  );
}

const HINGE_LAYOUT =
  "[@media(horizontal-viewport-segments:2)]:p-0 [@media(horizontal-viewport-segments:2)]:gap-x-0 [@media(horizontal-viewport-segments:2)]:[grid-template-areas:'cover_gap_panel'_'controls_gap_panel'] [@media(horizontal-viewport-segments:2)]:[grid-template-columns:env(viewport-segment-right_0_0)_calc(env(viewport-segment-left_1_0)-env(viewport-segment-right_0_0))_minmax(0,1fr)] [@media(vertical-viewport-segments:2)]:p-0 [@media(vertical-viewport-segments:2)]:[grid-template-areas:'cover'_'.'_'controls'_'panel'] [@media(vertical-viewport-segments:2)]:[grid-template-rows:env(viewport-segment-height_0_0)_calc(env(viewport-segment-top_0_1)-env(viewport-segment-bottom_0_0))_auto_minmax(0,1fr)] [@media(vertical-viewport-segments:2)]:[grid-template-columns:minmax(0,1fr)]";

function WideNowPlaying({ onClose }: { onClose: () => void }) {
  const { track, artworkId, album } = useCurrentTrack();
  const showVolume = useMediaQuery("(hover: hover) and (pointer: fine)");
  const [tab, setTab] = useState(storedTab);
  const similarity = useSimilarityAvailable();
  const names = TAB_NAMES.filter((name) => name !== "similar" || similarity);
  const ActivePanel = TABS[names.includes(tab) ? tab : "lyrics"].component;

  const selectTab = (next: NowPlayingTab) => {
    setTab(next);
    try {
      localStorage.setItem(TAB_KEY, next);
    } catch {
      // Storage may be unavailable.
    }
  };

  return (
    <div className="relative flex h-full flex-col">
      <header className="absolute inset-x-0 top-0 z-10 flex items-center justify-between gap-4 px-5 pt-[max(1rem,env(safe-area-inset-top))]">
        <Button
          variant="outline"
          size="icon"
          data-testid="now-playing-back"
          aria-label="Back"
          title="Close player"
          onClick={onClose}
        >
          <ChevronDown />
        </Button>
        <div className={pillGroupClass}>
          {names.map((name) => {
            const { title, icon: Icon } = TABS[name];
            return (
              <button
                key={name}
                type="button"
                aria-pressed={tab === name}
                className={pillClass}
                onClick={() => selectTab(name)}
              >
                <Icon className="size-4" />
                {title}
              </button>
            );
          })}
        </div>
      </header>
      <div
        className={cn(
          "grid min-h-0 flex-1 gap-x-[5vw] px-[4vw] pt-18 [@media(height<30rem)]:pt-14 pb-[max(1.5rem,env(safe-area-inset-bottom))] [grid-template-areas:'cover_panel'_'controls_panel'] [grid-template-columns:minmax(0,5fr)_minmax(0,6fr)] [grid-template-rows:minmax(0,1fr)_auto]",
          HINGE_LAYOUT,
        )}
      >
        <section className="@container-[size] grid min-h-0 place-items-end justify-items-start [grid-area:cover] [@media(height<30rem)]:invisible">
          <Cover
            key={artworkId}
            artworkId={artworkId}
            alt={track?.title ?? "Unknown track"}
            className="appear size-[min(100cqw,100cqh)] rounded-xl shadow-2xl"
            sizes="(min-width: 1536px) 720px, 45vw"
            eager
          />
        </section>
        <section
          aria-label="Playback controls"
          className="@container flex min-w-0 flex-col gap-4 pt-6 [grid-area:controls] [@media(height<30rem)]:gap-2 [@media(height<30rem)]:pt-0"
        >
          {track !== undefined && <NowPlayingTitle track={track} album={album} />}
          <SeekBar variant="stacked" track={track} />
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1 [@media(height<30rem)]:hidden">
              <ShuffleButton />
              <RepeatButton />
            </div>
            <div className="mx-auto max-@md:order-first max-@md:grid max-@md:w-full max-@md:justify-center">
              <Transport size="lg" />
            </div>
            <div className="flex items-center gap-1 [@media(height<30rem)]:hidden">
              <DjButton />
              <EternalButton />
              <DevicePicker />
            </div>
          </div>
          {showVolume && <VolumeControl className="hidden self-center [@media(height>=60rem)]:flex" />}
        </section>
        <section className="min-h-0 min-w-0 overflow-hidden [grid-area:panel]">
          <div key={tab} className="appear h-full">
            <ActivePanel />
          </div>
        </section>
      </div>
    </div>
  );
}
