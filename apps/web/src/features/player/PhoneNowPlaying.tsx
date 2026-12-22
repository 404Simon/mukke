import { useRouter } from "@tanstack/react-router";
import { AudioLines, ChevronDown, ListMusic, MicVocal } from "lucide-react";
import { useState } from "react";
import { useAlbum, useTrack } from "../../data/store";
import { useRegistry } from "../../shell/registry";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { Cover } from "../playlists/Cover";
import { ModeButtons } from "./ModeButtons";
import { EternalTab, LyricsTab, QueueTab } from "./panels";
import { SeekBar } from "./SeekBar";
import { ArtistNames } from "./TrackInfo";
import { Transport } from "./Transport";
import { usePlayerSelector } from "./player-hooks";

type ActiveView = "cover" | "lyrics" | "eternal";

export function PhoneNowPlaying({
  goBack,
  onTone,
}: {
  goBack: () => void;
  onTone: (color: string | null) => void;
}) {
  const router = useRouter();
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const album = useAlbum(track?.albumId ?? "");
  const topbarRight = useRegistry((state) => state.topbarRight);
  const [activeView, setActiveView] = useState<ActiveView>("cover");
  const [queueOpen, setQueueOpen] = useState(false);

  const toggleLyrics = () => {
    setActiveView((current) => (current === "lyrics" ? "cover" : "lyrics"));
  };

  const toggleEternal = () => {
    setActiveView((current) => (current === "eternal" ? "cover" : "eternal"));
  };

  if (queueOpen) {
    return (
      <div
        data-testid="phone-queue"
        className="flex h-full min-h-0 flex-col bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)]"
      >
        <QueueTab fullscreen onClose={() => setQueueOpen(false)} />
      </div>
    );
  }

  const header = (
    <header className="flex shrink-0 items-center gap-0.5 px-2 pt-[max(0.5rem,env(safe-area-inset-top))] pb-2">
      <Button
        variant="ghost"
        size="icon"
        data-testid="now-playing-back"
        aria-label="Back"
        onClick={goBack}
      >
        <ChevronDown className="size-5" />
      </Button>
      <span className="min-w-0 flex-1 truncate text-center text-xs font-medium tracking-wide text-muted-foreground uppercase">
        Now playing
      </span>
      <Button
        variant="ghost"
        size="icon"
        data-testid="now-playing-lyrics"
        aria-label="Lyrics"
        title="Lyrics"
        aria-pressed={activeView === "lyrics"}
        className={cn(
          "text-muted-foreground",
          activeView === "lyrics" && "bg-accent text-foreground",
        )}
        onClick={toggleLyrics}
      >
        <MicVocal />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        data-testid="now-playing-eternal"
        aria-label="Eternal view"
        title="Eternal view"
        aria-pressed={activeView === "eternal"}
        className={cn(
          "text-muted-foreground",
          activeView === "eternal" && "bg-accent text-foreground",
        )}
        onClick={toggleEternal}
      >
        <AudioLines />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        data-testid="now-playing-queue"
        aria-label="Queue"
        onClick={() => setQueueOpen(true)}
      >
        <ListMusic className="size-5" />
      </Button>
      {topbarRight.map((Slot, index) => (
        <Slot key={index} />
      ))}
    </header>
  );

  if (trackId === null) {
    return (
      <div className="flex h-full min-h-0 flex-col">
        {header}
        <div className="grid min-h-0 flex-1 place-items-center p-6">
          <EmptyState
            title="Nothing playing"
            description="Choose an album, playlist or track to start listening."
            action={
              <Button variant="outline" onClick={() => router.history.push("/playlists")}>
                Browse playlists
              </Button>
            }
          />
        </div>
      </div>
    );
  }

  if (track === undefined) {
    return (
      <div className="flex h-full min-h-0 flex-col">
        {header}
        <div className="grid min-h-0 flex-1 place-items-center p-6">
          <Spinner />
        </div>
      </div>
    );
  }

  const stage =
    activeView === "lyrics" ? (
      <div className="h-full w-full min-h-0 overflow-hidden rounded-[var(--radius-xl)] border border-border bg-muted/30">
        <LyricsTab />
      </div>
    ) : activeView === "eternal" ? (
      <div className="h-full w-full min-h-0 overflow-hidden rounded-[var(--radius-xl)] border border-border bg-muted/30">
        <EternalTab />
      </div>
    ) : (
      <Cover
        artworkId={track.artworkId}
        alt={track.title}
        className="aspect-square w-full max-w-[min(100%,44dvh)] rounded-[var(--radius-xl)] shadow-2xl"
        sizes="(max-width: 768px) 90vw, 420px"
        eager
        onTone={onTone}
        transitionName="player-cover"
      />
    );

  return (
    <div className="flex h-full min-h-0 flex-col">
      {header}
      <div className="flex min-h-0 flex-1 flex-col px-4 pb-2">
        <div
          data-testid="now-playing-stage"
          className="flex min-h-0 flex-1 items-center justify-center"
        >
          {stage}
        </div>
        <div className="mt-3 shrink-0 text-center">
          <h1
            data-testid="now-playing-title"
            className="truncate text-xl font-semibold tracking-tight"
          >
            {track.title}
          </h1>
          <p className="mt-0.5 truncate text-sm text-muted-foreground">
            <ArtistNames ids={track.artistIds} />
            {album === undefined ? null : (
              <>
                <span className="mx-1.5">·</span>
                {album.title}
              </>
            )}
          </p>
        </div>
      </div>
      <section
        aria-label="Playback controls"
        className="shrink-0 border-t border-border bg-background px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]"
      >
        <SeekBar className="w-full" fallbackDurationMs={track.durationMs} />
        <div className="mt-1 flex items-center justify-center">
          <Transport size="lg" />
        </div>
        <div className="mt-1 flex items-center justify-center">
          <ModeButtons />
        </div>
      </section>
    </div>
  );
}
