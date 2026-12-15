import { useRouter } from "@tanstack/react-router";
import { ArrowLeft, AudioLines, ListMusic, MicVocal } from "lucide-react";
import { useState, type ComponentType } from "react";
import { useAlbum, useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { PlayerCover } from "./Cover";
import { transitionNavigate } from "./navigation";
import { EternalTab, LyricsTab, QueueTab } from "./panels";
import { ArtistNames } from "./PlayerBar";
import { usePlayerSelector } from "./player-hooks";

type NowPlayingTab = "queue" | "lyrics" | "eternal";

const NOW_PLAYING_TAB_KEY = "mukke-now-playing-tab";

const tabs: { name: NowPlayingTab; title: string; icon: typeof ListMusic; component: ComponentType }[] = [
  { name: "queue", title: "Queue", icon: ListMusic, component: QueueTab },
  { name: "lyrics", title: "Lyrics", icon: MicVocal, component: LyricsTab },
  { name: "eternal", title: "Eternal", icon: AudioLines, component: EternalTab },
];

function initialTab(): NowPlayingTab {
  try {
    const stored = localStorage.getItem(NOW_PLAYING_TAB_KEY);
    if (tabs.some((tab) => tab.name === stored)) return stored as NowPlayingTab;
  } catch {
    // Storage may be unavailable.
  }
  return "lyrics";
}

export function NowPlayingPage() {
  const router = useRouter();
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const album = useAlbum(track?.albumId ?? "");
  const [tab, setTab] = useState<NowPlayingTab>(initialTab);
  const [tone, setTone] = useState<string | null>(null);
  const ActivePanel = tabs.find((candidate) => candidate.name === tab)?.component ?? LyricsTab;

  const selectTab = (next: NowPlayingTab) => {
    setTab(next);
    try {
      localStorage.setItem(NOW_PLAYING_TAB_KEY, next);
    } catch {
      // Storage may be unavailable.
    }
  };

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
          {tabs.map(({ name, title, icon: Icon }) => (
            <Button
              key={name}
              variant="ghost"
              size="sm"
              aria-pressed={tab === name}
              className="aria-pressed:bg-accent aria-pressed:text-foreground"
              onClick={() => selectTab(name)}
            >
              <Icon className="size-4" />
              <span className="hidden sm:inline">{title}</span>
            </Button>
          ))}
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
            <ActivePanel />
          </div>
        </div>
      )}
    </div>
  );
}
