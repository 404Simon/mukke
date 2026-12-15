import { useRouterState } from "@tanstack/react-router";
import { Heart } from "lucide-react";
import { Fragment } from "react";
import { useArtist, useIsLiked, useTrack } from "../../data/store";
import { useSession } from "../../data/session";
import { setLike } from "../playlists";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { PlayerCover } from "./Cover";
import { usePlayerSelector } from "./player-hooks";

function ArtistName({ id }: { id: string }) {
  const artist = useArtist(id);
  return <span>{artist?.name ?? "Unknown artist"}</span>;
}

export function ArtistNames({ ids }: { ids: readonly string[] }) {
  if (ids.length === 0) return <>Unknown artist</>;
  return (
    <>
      {ids.map((id, index) => (
        <Fragment key={id}>
          {index > 0 ? ", " : null}
          <ArtistName id={id} />
        </Fragment>
      ))}
    </>
  );
}

function TrackLikeButton({ trackId, title }: { trackId: string; title: string }) {
  const liked = useIsLiked("track", trackId);
  const role = useSession((state) => state.user?.role);
  if (role === "guest" || role === undefined) return null;
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="player-like"
      aria-label={liked ? `Unlike ${title}` : `Like ${title}`}
      aria-pressed={liked}
      className="shrink-0 text-muted-foreground"
      onClick={() => {
        void setLike("track", trackId, !liked);
      }}
    >
      <Heart className={cn("size-4", liked && "fill-current text-red-500")} />
    </Button>
  );
}

export function TrackInfo({
  compact = false,
  onOpen,
}: {
  compact?: boolean;
  onOpen?: () => void;
}) {
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const title = track?.title ?? "Nothing playing";
  return (
    <div className={cn("flex min-w-0 items-center gap-2", compact && "flex-1")}>
      <button
        type="button"
        aria-label="Open now playing"
        data-testid="player-cover"
        onClick={onOpen}
        className="shrink-0 cursor-pointer rounded-[var(--radius-sm)]"
      >
        <PlayerCover
          artworkId={track?.artworkId}
          alt={title}
          className="size-11"
          sizes="44px"
          eager
          transitionName={pathname === "/now-playing" ? undefined : "player-cover"}
        />
      </button>
      <div className="min-w-0">
        <button
          type="button"
          data-testid="player-title"
          onClick={onOpen}
          className="block max-w-full cursor-pointer truncate text-left text-sm font-medium hover:underline"
        >
          {title}
        </button>
        <p className="truncate text-xs text-muted-foreground">
          {track === undefined ? "Nothing queued" : <ArtistNames ids={track.artistIds} />}
        </p>
      </div>
      {!compact && trackId !== null && <TrackLikeButton trackId={trackId} title={title} />}
    </div>
  );
}
