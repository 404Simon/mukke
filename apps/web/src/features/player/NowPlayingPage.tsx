import { useRouter } from "@tanstack/react-router";
import { ArrowLeft, AudioLines, ListMusic, MicVocal } from "lucide-react";
import { useState } from "react";
import { useAlbum, useTrack } from "../../data/store";
import { useShellUi } from "../../shell/ui-state";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { PlayerCover } from "./Cover";
import { LyricsPanel } from "./LyricsPanel";
import { transitionNavigate } from "./navigation";
import { ArtistNames } from "./PlayerBar";
import { usePlayerSelector } from "./player-hooks";

export function NowPlayingPage() {
  const router = useRouter();
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const album = useAlbum(track?.albumId ?? "");
  const openRightPanel = useShellUi((state) => state.openRightPanel);
  const [tone, setTone] = useState<string | null>(null);

  const goBack = () => {
    transitionNavigate(() => {
      if (router.history.canGoBack()) router.history.back();
      else router.history.push("/");
    });
  };

  return (
    <div
      data-testid="now-playing"
      className="relative flex h-full min-h-0 flex-col overflow-hidden"
      style={{
        backgroundColor: "var(--background)",
        backgroundImage:
          tone === null
            ? undefined
            : `radial-gradient(85% 85% at 28% 12%, color-mix(in srgb, ${tone} 40%, transparent), transparent 72%)`,
      }}
    >
      <div className="flex shrink-0 items-center gap-2 px-3 py-2 sm:px-5">
        <Button
          variant="ghost"
          size="sm"
          data-testid="now-playing-back"
          onClick={goBack}
        >
          <ArrowLeft className="size-4" />
          Back
        </Button>
        <span className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
          Now playing
        </span>
        <div className="ml-auto flex items-center gap-0.5">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => openRightPanel("queue")}
          >
            <ListMusic className="size-4" />
            <span className="hidden sm:inline">Queue</span>
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => openRightPanel("lyrics")}
          >
            <MicVocal className="size-4" />
            <span className="hidden sm:inline">Lyrics</span>
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => openRightPanel("eternal")}
          >
            <AudioLines className="size-4" />
            <span className="hidden sm:inline">Eternal</span>
          </Button>
        </div>
      </div>

      {trackId === null ? (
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
      ) : track === undefined ? (
        <div className="grid min-h-0 flex-1 place-items-center p-6">
          <Spinner />
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-auto p-4 sm:p-6 lg:flex-row lg:gap-10 lg:overflow-hidden lg:p-10">
          <div className="flex shrink-0 flex-col items-center justify-center gap-4 lg:min-h-0 lg:w-1/2">
            <PlayerCover
              artworkId={track.artworkId}
              alt={track.title}
              className="aspect-square w-full max-w-[min(48vh,420px)] rounded-[var(--radius-xl)] shadow-2xl"
              sizes="(max-width: 1024px) 80vw, 420px"
              eager
              tone={setTone}
              transitionName="player-cover"
            />
            <div className="w-full max-w-[min(48vh,420px)] text-center">
              <h1
                data-testid="now-playing-title"
                className="line-clamp-2 text-xl font-semibold tracking-tight sm:text-2xl"
              >
                {track.title}
              </h1>
              <p className="mt-1 truncate text-sm text-muted-foreground">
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
          <div className="glass flex min-h-[320px] min-w-0 flex-1 flex-col overflow-hidden rounded-[var(--radius-xl)] border border-border lg:min-h-0">
            <LyricsPanel className="flex-1" />
          </div>
        </div>
      )}
    </div>
  );
}
