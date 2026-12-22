import { ChevronDown, ListMusic, MicVocal, Waypoints } from "lucide-react";
import { useRef, useState } from "react";
import { Button } from "../../ui/button";
import { useSwipeDismiss } from "../../ui/swipe-dismiss";
import DevicePicker from "../connect/DevicePicker";
import { Cover } from "../playlists/Cover";
import { EternalButton, RepeatButton, ShuffleButton, ToggleButton } from "./ModeButtons";
import { NowPlayingTitle } from "./NowPlayingTitle";
import { EternalTab, LyricsTab, QueueTab } from "./panels";
import { usePlayerSelector } from "./player-hooks";
import { SeekBar } from "./SeekBar";
import { useCurrentTrack } from "./TrackInfo";
import { Transport } from "./Transport";

type View = "cover" | "lyrics" | "eternal" | "queue";

export function PhoneNowPlaying({ goBack }: { goBack: () => void }) {
  const { track, artworkId, album } = useCurrentTrack();
  const contextLabel = usePlayerSelector((state) => state.queue.contextLabel);
  const [view, setView] = useState<View>("cover");
  const rootRef = useRef<HTMLDivElement | null>(null);
  const swipe = useSwipeDismiss({ axis: "y", direction: 1, targetRef: rootRef, onClose: goBack });
  const toggle = (next: View) => setView((current) => (current === next ? "cover" : next));

  if (view === "queue") {
    return (
      <div
        data-testid="phone-queue"
        className="relative h-full bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)]"
      >
        <QueueTab fullscreen onClose={() => setView("cover")} />
      </div>
    );
  }

  return (
    <div
      ref={rootRef}
      className="relative flex h-full flex-col gap-3 px-5 pt-[max(0.75rem,env(safe-area-inset-top))] pb-[max(1rem,env(safe-area-inset-bottom))]"
    >
      <header {...swipe} className="flex shrink-0 touch-none items-center gap-2">
        <Button
          variant="ghost"
          size="icon"
          data-testid="now-playing-back"
          aria-label="Back"
          className="-ml-2"
          onClick={goBack}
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
        {view === "cover" ? (
          <Cover
            artworkId={artworkId}
            alt={track?.title ?? "Unknown track"}
            className="size-[min(100cqw,100cqh)] rounded-xl shadow-2xl"
            sizes="92vw"
            eager
            transitionName="player-cover"
          />
        ) : (
          <div className="size-full overflow-hidden">
            {view === "lyrics" ? <LyricsTab /> : <EternalTab />}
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
