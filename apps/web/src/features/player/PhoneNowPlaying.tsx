import { AudioLines, ChevronDown, Disc3, ListMusic, MicVocal, Waypoints } from "lucide-react";
import { useState, type RefObject } from "react";
import { Button } from "../../ui/button";
import { useSwipeDismiss } from "../../ui/swipe-dismiss";
import DevicePicker from "../connect/DevicePicker";
import { Cover } from "../playlists/Cover";
import { EternalButton, RepeatButton, ShuffleButton, ToggleButton } from "./ModeButtons";
import { NowPlayingTitle } from "./NowPlayingTitle";
import { useSimilarityAvailable } from "../library/similar";
import { DjTab, EternalTab, LyricsTab, QueueTab, SimilarTab } from "./panels";
import { usePlayerSelector } from "./player-hooks";
import { SeekBar } from "./SeekBar";
import { useCurrentTrack } from "./TrackInfo";
import { Transport } from "./Transport";

type View = "cover" | "lyrics" | "dj" | "similar" | "eternal" | "queue";

const STAGES = { lyrics: LyricsTab, dj: DjTab, similar: SimilarTab, eternal: EternalTab };

export function PhoneNowPlaying({
  sheetRef,
  onClose,
}: {
  sheetRef: RefObject<HTMLDivElement | null>;
  onClose: () => void;
}) {
  const { track, artworkId, album } = useCurrentTrack();
  const contextLabel = usePlayerSelector((state) => state.queue.contextLabel);
  const mixing = usePlayerSelector((state) => state.dj.enabled);
  const [view, setView] = useState<View>("cover");
  const swipe = useSwipeDismiss({ axis: "y", direction: 1, targetRef: sheetRef, onClose });
  const similarity = useSimilarityAvailable();
  const toggle = (next: View) => setView((current) => (current === next ? "cover" : next));

  if (view === "queue") {
    return (
      <div
        data-testid="phone-queue"
        className="appear relative h-full bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)]"
      >
        <QueueTab fullscreen onClose={() => setView("cover")} />
      </div>
    );
  }

  const Stage = view === "cover" ? null : STAGES[view];
  return (
    <div className="relative flex h-full flex-col gap-3 px-5 pt-[max(0.75rem,env(safe-area-inset-top))] pb-[max(1rem,env(safe-area-inset-bottom))]">
      <header {...swipe} className="flex shrink-0 touch-none items-center gap-2">
        <Button
          variant="ghost"
          size="icon"
          data-testid="now-playing-back"
          aria-label="Back"
          className="-ml-2"
          onClick={onClose}
        >
          <ChevronDown className="size-6" />
        </Button>
        <p className="min-w-0 flex-1 truncate text-center text-sm font-semibold">
          {contextLabel ?? "Now playing"}
        </p>
        <span className="-mr-2 grid size-(--control-h) place-items-center">
          <DevicePicker />
        </span>
      </header>
      <div
        data-testid="now-playing-stage"
        {...(view === "cover" && swipe)}
        className="@container-[size] -mx-1 grid min-h-0 flex-1 place-items-center data-[view=cover]:touch-none"
        data-view={view}
      >
        {Stage === null ? (
          <Cover
            key={artworkId}
            artworkId={artworkId}
            alt={track?.title ?? "Unknown track"}
            className="appear size-[min(100cqw,100cqh)] rounded-xl shadow-2xl"
            sizes="92vw"
            eager
          />
        ) : (
          <div key={view} className="appear size-full overflow-hidden">
            <Stage />
          </div>
        )}
      </div>
      <section aria-label="Playback controls" className="flex shrink-0 flex-col gap-2 pt-2">
        {track !== undefined && <NowPlayingTitle track={track} album={album} />}
        <SeekBar variant="stacked" track={track} />
        <div className="-mx-2 flex items-center justify-between">
          <ShuffleButton />
          <Transport size="lg" />
          <RepeatButton />
        </div>
        <div className="-mx-2 mt-1 flex items-center justify-between">
          <ToggleButton
            data-testid="now-playing-lyrics"
            label="Lyrics"
            pressed={view === "lyrics"}
            icon={MicVocal}
            onClick={() => toggle("lyrics")}
          />
          <ToggleButton
            data-testid="now-playing-dj"
            label="Auto DJ"
            pressed={view === "dj" || mixing}
            icon={Disc3}
            onClick={() => toggle("dj")}
          />
          {similarity && (
            <ToggleButton
              data-testid="now-playing-similar"
              label="Similar songs"
              pressed={view === "similar"}
              icon={AudioLines}
              onClick={() => toggle("similar")}
            />
          )}
          <EternalButton />
          <ToggleButton
            data-testid="now-playing-eternal"
            label="Beat map"
            pressed={view === "eternal"}
            icon={Waypoints}
            onClick={() => toggle("eternal")}
          />
          <Button
            variant="ghost"
            size="icon"
            data-testid="now-playing-queue"
            aria-label="Queue"
            className="text-foreground/75"
            onClick={() => setView("queue")}
          >
            <ListMusic />
          </Button>
        </div>
      </section>
    </div>
  );
}
