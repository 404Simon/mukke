import { Link } from "@tanstack/react-router";
import { Play } from "lucide-react";
import { memo } from "react";
import type { Album } from "../../api/types";
import { useAlbumTracks, useArtist } from "../../data/store";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { Cover } from "../playlists/Cover";
import { playTrackIds } from "./actions";

export const AlbumCard = memo(function AlbumCard({
  album,
  className,
  sizes = "(min-width: 640px) 168px, 148px",
}: {
  album: Album;
  className?: string;
  sizes?: string;
}) {
  const artist = useArtist(album.artistId);
  const tracks = useAlbumTracks(album.id);
  return (
    <div
      data-testid="album-card"
      data-album-id={album.id}
      className={cn(
        "group relative flex min-w-0 flex-col gap-2 rounded-[var(--radius-md)] p-1.5 hover:bg-accent/40 active:bg-accent/70 focus-within:bg-accent/40",
        className,
      )}
    >
      <div className="relative">
        <Link
          to="/albums/$id"
          params={{ id: album.id }}
          aria-label={`Open album ${album.title}`}
          className="block rounded-[var(--radius-md)]"
        >
          <Cover
            artworkId={album.artworkId}
            alt={album.title}
            className="aspect-square w-full rounded-[var(--radius-md)]"
            sizes={sizes}
          />
        </Link>
        <Button
          size="icon"
          aria-label={`Play ${album.title}`}
          className="absolute right-2 bottom-2 opacity-0 shadow-lg group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 [@media(pointer:coarse)]:opacity-100"
          disabled={tracks.length === 0}
          onClick={(event) => {
            event.preventDefault();
            event.stopPropagation();
            playTrackIds(
              tracks.map((track) => track.id),
              0,
              album.title,
            );
          }}
        >
          <Play className="size-4" />
        </Button>
      </div>
      <div className="min-w-0 px-0.5">
        <Link
          to="/albums/$id"
          params={{ id: album.id }}
          className="block truncate text-sm font-medium hover:underline"
        >
          {album.title}
        </Link>
        <p className="truncate text-xs text-muted-foreground">
          {artist?.name ?? "Unknown artist"}
          {album.year !== undefined && album.year !== null ? ` · ${album.year}` : ""}
        </p>
      </div>
    </div>
  );
});

export function AlbumRow({
  albums,
  testId,
}: {
  albums: readonly Album[];
  testId?: string;
}) {
  return (
    <div
      data-testid={testId}
      className="flex gap-2 overflow-x-auto pb-2 [scrollbar-width:thin]"
    >
      {albums.map((album) => (
        <div
          key={album.id}
          className="w-36 shrink-0 [content-visibility:auto] [contain-intrinsic-size:160px_220px] sm:w-40"
        >
          <AlbumCard album={album} />
        </div>
      ))}
    </div>
  );
}
