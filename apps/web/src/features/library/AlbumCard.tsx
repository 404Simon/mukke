import { Link } from "@tanstack/react-router";
import { Play } from "lucide-react";
import { memo, use, type ReactNode } from "react";
import type { Album } from "../../api/types";
import { useAlbumTracks, useArtist } from "../../data/store";
import { useHeroSource } from "../../shell/motion";
import { cn } from "../../ui/utils";
import { Cover } from "../playlists/Cover";
import { playTrackIds } from "./actions";
import { Shelf, ShelfContext } from "./Shelf";

export function MediaCard({
  to,
  id,
  title,
  subtitle,
  cover,
  round = false,
  trackIds,
  testId,
}: {
  to: "/albums/$id" | "/artists/$id" | "/playlists/$id";
  id: string;
  title: string;
  subtitle: ReactNode;
  cover: ReactNode;
  round?: boolean;
  trackIds?: () => string[];
  testId: string;
}) {
  const hero = useHeroSource(`${use(ShelfContext)}:${to}:${id}`);
  return (
    <div data-testid={testId} data-id={id} className="group relative min-w-0">
      <Link
        to={to}
        params={{ id }}
        onClick={hero.prepare}
        className="block rounded-md transition-transform duration-(--quick) ease-(--ease-out) active:scale-[0.97]"
        aria-label={title}
      >
        <div ref={hero.ref} className={cn("overflow-hidden", round ? "rounded-full" : "rounded-md")}>
          {cover}
        </div>
        <p className={cn("mt-2.5 truncate font-semibold", round && "text-center")}>{title}</p>
        <p className={cn("truncate text-sm text-muted-foreground", round && "text-center")}>{subtitle}</p>
      </Link>
      {trackIds !== undefined && (
        <div className="pointer-events-none absolute inset-x-0 top-0 aspect-square [@media(hover:none)]:hidden">
          <button
            type="button"
            aria-label={`Play ${title}`}
            onClick={() => playTrackIds(trackIds(), 0, title)}
            className="pointer-events-auto absolute right-2.5 bottom-2.5 grid size-12 translate-y-1.5 cursor-pointer place-items-center rounded-full bg-primary text-primary-foreground opacity-0 shadow-lg transition-[transform,opacity] duration-200 ease-(--ease-out) group-focus-within:translate-y-0 group-focus-within:opacity-100 group-hover:translate-y-0 group-hover:opacity-100 active:scale-95"
          >
            <Play className="ml-0.5 size-5 fill-current" />
          </button>
        </div>
      )}
    </div>
  );
}

export const AlbumCard = memo(function AlbumCard({
  album,
  sizes = "(min-width: 672px) 200px, 45vw",
}: {
  album: Album;
  sizes?: string;
}) {
  const artist = useArtist(album.artistId);
  const tracks = useAlbumTracks(album.id);
  return (
    <MediaCard
      to="/albums/$id"
      id={album.id}
      testId="album-card"
      title={album.title}
      subtitle={[artist?.name ?? "Unknown artist", album.year].filter(Boolean).join(" · ")}
      cover={
        <Cover
          artworkId={album.artworkId}
          alt={album.title}
          sizes={sizes}
          className="aspect-square w-full rounded-md"
        />
      }
      trackIds={() => tracks.map((track) => track.id)}
    />
  );
});

export function AlbumShelf({
  title,
  albums,
  testId,
  action,
}: {
  title: string;
  albums: readonly Album[];
  testId?: string;
  action?: ReactNode;
}) {
  if (albums.length === 0) return null;
  return (
    <Shelf title={title} testId={testId} action={action}>
      {albums.map((album) => (
        <AlbumCard key={album.id} album={album} />
      ))}
    </Shelf>
  );
}
