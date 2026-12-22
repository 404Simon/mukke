import { useRouter } from "@tanstack/react-router";
import { ArrowLeft, AudioLines, ChevronDown, ListMusic, MicVocal } from "lucide-react";
import { useRef, useState, type ComponentType } from "react";
import { useAlbum, useTrack } from "../../data/store";
import { useLayoutMode, useMediaQuery } from "../../shell/media";
import { useRegistry } from "../../shell/registry";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { Cover } from "../playlists/Cover";
import { ModeButtons } from "./ModeButtons";
import { PhoneNowPlaying } from "./PhoneNowPlaying";
import { transitionNavigate } from "./navigation";
import { EternalTab, LyricsTab, QueueTab } from "./panels";
import { SeekBar } from "./SeekBar";
import { ArtistNames } from "./TrackInfo";
import { Transport } from "./Transport";
import { VolumeControl } from "./VolumeControl";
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
  const mode = useLayoutMode();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const goBack = () => {
    transitionNavigate(() => {
      if (router.history.canGoBack()) router.history.back();
      else router.history.push("/");
    });
  };
  const onTone = (color: string | null) => {
    const element = rootRef.current;
    if (element === null) return;
    if (color === null) element.style.removeProperty("--np-tone");
    else element.style.setProperty("--np-tone", color);
  };
  return (
    <div
      ref={rootRef}
      data-testid="now-playing"
      className="relative flex h-full min-h-0 flex-col overflow-hidden"
      style={{
        backgroundColor: "var(--background)",
        backgroundImage:
          "radial-gradient(85% 85% at 28% 12%, color-mix(in srgb, var(--np-tone, transparent) 40%, transparent), transparent 72%)",
      }}
    >
      {mode === "phone" ? (
        <PhoneNowPlaying goBack={goBack} onTone={onTone} />
      ) : (
        <WideNowPlaying goBack={goBack} onTone={onTone} />
      )}
    </div>
  );
}

function WideNowPlaying({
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
  const showVolume = useMediaQuery("(hover: hover) and (pointer: fine)");
  const [tab, setTab] = useState<NowPlayingTab>(initialTab);
  const ActivePanel = tabs.find((candidate) => candidate.name === tab)?.component ?? LyricsTab;

  const selectTab = (next: NowPlayingTab) => {
    setTab(next);
    try {
      localStorage.setItem(NOW_PLAYING_TAB_KEY, next);
    } catch {
      // Storage may be unavailable.
    }
  };

  return (
    <>
      <div className="flex shrink-0 items-center gap-2 px-3 py-2 sm:px-5 [@media(vertical-viewport-segments:2)]:hidden">
        <Button
          variant="ghost"
          size="sm"
          data-testid="now-playing-back"
          aria-label="Back"
          onClick={goBack}
        >
          <ChevronDown className="size-4 md:hidden" />
          <ArrowLeft className="hidden size-4 md:inline-block" />
          <span className="hidden sm:inline">Back</span>
        </Button>
        <span className="hidden text-xs font-medium tracking-wide text-muted-foreground uppercase sm:inline">
          Now playing
        </span>
        <div className="ml-auto flex items-center gap-0.5">
          {tabs.map(({ name, title, icon: Icon }) => (
            <Button
              key={name}
              variant="ghost"
              size="sm"
              aria-label={title}
              aria-pressed={tab === name}
              className="aria-pressed:bg-accent aria-pressed:text-foreground"
              onClick={() => selectTab(name)}
            >
              <Icon className="size-4" />
              <span className="hidden sm:inline">{title}</span>
            </Button>
          ))}
        </div>
        <div className="flex items-center gap-0.5 md:hidden">
          {topbarRight.map((Slot, index) => (
            <Slot key={index} />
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
        <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden p-4 sm:p-6 md:grid-cols-2 md:gap-6 lg:p-10 [grid-template-areas:'cover'_'controls'_'panel'] [grid-template-rows:auto_auto_minmax(0,1fr)] md:[grid-template-areas:'cover_panel'_'controls_panel'] md:[grid-template-rows:auto_minmax(0,1fr)] [@media(horizontal-viewport-segments:2)]:p-0 [@media(horizontal-viewport-segments:2)]:[grid-template-areas:'cover_gap_panel'_'controls_gap_panel'] [@media(horizontal-viewport-segments:2)]:[grid-template-columns:env(viewport-segment-right_0_0)_calc(env(viewport-segment-left_1_0)-env(viewport-segment-right_0_0))_minmax(0,1fr)] [@media(vertical-viewport-segments:2)]:p-0 [@media(vertical-viewport-segments:2)]:[grid-template-areas:'cover'_'.'_'controls'_'panel'] [@media(vertical-viewport-segments:2)]:[grid-template-rows:env(viewport-segment-height_0_0)_calc(env(viewport-segment-top_0_1)-env(viewport-segment-bottom_0_0))_auto_minmax(0,1fr)] [@media(vertical-viewport-segments:2)]:[grid-template-columns:minmax(0,1fr)]">
          <section className="flex min-h-0 flex-col items-center justify-center gap-4 [grid-area:cover]">
            <Cover
              artworkId={track.artworkId}
              alt={track.title}
              className="aspect-square w-full max-w-[min(38dvh,420px)] rounded-[var(--radius-xl)] shadow-2xl"
              sizes="(max-width: 768px) 80vw, 420px"
              eager
              onTone={onTone}
              transitionName="player-cover"
            />
            <div className="w-full max-w-[min(38dvh,420px)] text-center">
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
          </section>

          <section className="flex flex-col items-center gap-2 [grid-area:controls]">
            <SeekBar className="w-full max-w-2xl" fallbackDurationMs={track.durationMs} />
            <Transport size="lg" />
            <div className="flex flex-wrap items-center justify-center gap-2">
              <ModeButtons />
              {showVolume && <VolumeControl sliderClassName="w-36" />}
            </div>
          </section>

          <section className="glass flex min-h-0 min-w-0 flex-col overflow-hidden rounded-[var(--radius-xl)] border border-border [grid-area:panel]">
            <ActivePanel />
          </section>
        </div>
      )}
    </>
  );
}
