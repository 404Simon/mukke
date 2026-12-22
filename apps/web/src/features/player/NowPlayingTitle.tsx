import { Link } from "@tanstack/react-router";
import type { Album, Track } from "../../api/types";
import { cn } from "../../ui/utils";
import { ArtistNames } from "../playlists/Artists";
import { LikeButton } from "../playlists/LikeButton";

const LONG_TITLE = 22;

export function NowPlayingTitle({ track, album }: { track: Track; album: Album | undefined }) {
  return (
    <div className="flex items-end justify-between gap-4">
      <div className="min-w-0">
        <h1
          data-testid="now-playing-title"
          className={cn(
            "poster line-clamp-2 pt-1",
            track.title.length > LONG_TITLE ? "text-4xl lg:text-5xl" : "text-5xl lg:text-7xl",
          )}
        >
          {track.title}
        </h1>
        <p className="mt-1 truncate text-foreground/80 lg:text-lg">
          <ArtistNames ids={track.artistIds} />
          {album !== undefined && (
            <>
              {" · "}
              <Link to="/albums/$id" params={{ id: album.id }} className="hover:text-foreground hover:underline">
                {album.title}
              </Link>
            </>
          )}
        </p>
      </div>
      <LikeButton
        kind="track"
        itemId={track.id}
        label={track.title}
        className="text-foreground [&_svg]:size-7!"
      />
    </div>
  );
}
