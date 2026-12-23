import { Ellipsis, Play } from "lucide-react";
import type { ComponentPropsWithoutRef, ReactNode } from "react";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { formatDuration } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { showContextMenuAt } from "./context-menu";
import { useTrackPlayback, type TrackPlayback } from "./hooks";
import { SwipeToQueue } from "./SwipeToQueue";

export const rowClass =
  "group/row relative mx-2 flex h-(--row-h) items-center gap-3 rounded-md px-2 -outline-offset-2 select-none hover:bg-foreground/7 focus-visible:bg-foreground/7 active:bg-foreground/11 data-[selected]:bg-foreground/12 @2xl:mx-4 @2xl:px-3";

export function isRowControl(target: EventTarget): boolean {
  return target instanceof Element && target.closest("button, a") !== null;
}

export function PlayingBars({ playing }: { playing: boolean }) {
  return (
    <span aria-hidden="true" data-playing={playing ? "" : undefined} className="playing-bars">
      <i />
      <i />
      <i />
    </span>
  );
}

function PlayGlyph({ playback, idle }: { playback: TrackPlayback; idle: ReactNode }) {
  if (playback !== "none") return <PlayingBars playing={playback === "playing"} />;
  return (
    <>
      <span className="group-hover/row:invisible">{idle}</span>
      <Play className="absolute size-4 fill-current opacity-0 group-hover/row:opacity-100" />
    </>
  );
}

export function RowMenuButton({ title }: { title: string }) {
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="track-actions"
      aria-label={`Actions for ${title}`}
      title="Actions"
      className="-mr-1.5 text-muted-foreground hover:text-foreground"
      onClick={(event) => {
        event.stopPropagation();
        showContextMenuAt(event.currentTarget);
      }}
    >
      <Ellipsis />
    </Button>
  );
}

export interface TrackLineProps extends Omit<ComponentPropsWithoutRef<"div">, "onPlay"> {
  trackId: string;
  onPlay: () => void;
  number?: number;
  tools?: ReactNode;
  columns?: ReactNode;
}

export function TrackLine({
  trackId,
  onPlay,
  number,
  tools,
  columns,
  className,
  children,
  ...props
}: TrackLineProps) {
  const track = useTrack(trackId);
  const playback = useTrackPlayback(trackId);
  const title = track?.title ?? "Unknown track";
  return (
    <SwipeToQueue trackIds={() => [trackId]}>
      <div
        data-track-id={trackId}
        data-current={playback === "none" ? undefined : ""}
        className={cn(rowClass, className)}
        {...props}
      >
        <button
          type="button"
          tabIndex={-1}
          aria-label={`Play ${title}`}
          onClick={(event) => {
            event.stopPropagation();
            onPlay();
          }}
          className={cn(
            "relative grid shrink-0 cursor-pointer place-items-center rounded-sm",
            number === undefined
              ? "size-[calc(var(--row-h)-0.875rem)] overflow-hidden text-white"
              : "size-8 text-sm text-muted-foreground tabular group-hover/row:text-foreground",
            playback !== "none" && number !== undefined && "text-tint",
          )}
        >
          {number === undefined ? (
            <>
              <Cover artworkId={track?.artworkId} alt={title} className="size-full" />
              <span
                className={cn(
                  "absolute inset-0 grid place-items-center bg-black/55 opacity-0 group-hover/row:opacity-100",
                  playback !== "none" && "opacity-100",
                )}
              >
                <PlayGlyph playback={playback} idle={null} />
              </span>
            </>
          ) : (
            <PlayGlyph playback={playback} idle={number} />
          )}
        </button>
        <div className="min-w-0 flex-[3]">
          <p className={cn("truncate font-medium", playback !== "none" && "text-tint")} title={title}>
            {title}
          </p>
          <p className="truncate text-sm text-muted-foreground">
            <ArtistNames ids={track?.artistIds ?? []} />
          </p>
        </div>
        {columns}
        {tools}
        <span className="hidden @lg:block">
          <LikeButton
            kind="track"
            itemId={trackId}
            label={title}
            className="group-hover/row:opacity-100 group-focus-within/row:opacity-100 not-aria-pressed:opacity-0 [@media(pointer:coarse)]:opacity-100!"
          />
        </span>
        <span className="hidden w-11 shrink-0 text-right text-sm text-muted-foreground tabular @md:block">
          {track === undefined ? "" : formatDuration(track.durationMs)}
        </span>
        <RowMenuButton title={title} />
        {children}
      </div>
    </SwipeToQueue>
  );
}
