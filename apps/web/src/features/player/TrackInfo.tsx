import { useAlbum, useTrack } from "../../data/store";
import { cn } from "../../ui/utils";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { LikeButton } from "../playlists/LikeButton";
import { usePlayerSelector } from "./player-hooks";

export function useCurrentTrack() {
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const album = useAlbum(track?.albumId ?? "");
  return { trackId, track, artworkId: track?.artworkId ?? album?.artworkId, album };
}

export function TrackInfo({ compact = false, onOpen }: { compact?: boolean; onOpen: () => void }) {
  const { trackId, track, artworkId } = useCurrentTrack();
  const title = track?.title ?? "Nothing playing";
  return (
    <div className={cn("flex min-w-0 items-center gap-3", compact && "flex-1")}>
      {trackId !== null && (
        <button
          type="button"
          aria-label="Open now playing"
          data-testid="player-cover"
          onClick={onOpen}
          className="shrink-0 cursor-pointer rounded-md"
        >
          <Cover
            artworkId={artworkId}
            alt={title}
            className={cn("rounded-md", compact ? "size-11" : "size-14")}
            sizes="64px"
            eager
            transitionName="player-cover"
          />
        </button>
      )}
      <div className="min-w-0">
        <button
          type="button"
          data-testid="player-title"
          onClick={onOpen}
          className="block max-w-full cursor-pointer truncate text-left font-semibold hover:underline"
        >
          {title}
        </button>
        <p className="truncate text-sm text-foreground/75">
          {track === undefined ? "Pick something to play" : <ArtistNames ids={track.artistIds} />}
        </p>
      </div>
      {!compact && trackId !== null && (
        <LikeButton kind="track" itemId={trackId} label={title} className="hidden text-foreground/75 @4xl:inline-flex" />
      )}
    </div>
  );
}
