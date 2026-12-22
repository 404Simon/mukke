import { usePlaylistSummary } from "../../data/store";
import { cn } from "../../ui/utils";
import { Cover } from "./Cover";

const MOSAIC_TILES = 4;

export function PlaylistCover({
  playlistId,
  name,
  sizes,
  className,
}: {
  playlistId: string;
  name: string;
  sizes?: string;
  className?: string;
}) {
  const { artworkIds } = usePlaylistSummary(playlistId);
  if (artworkIds.length < MOSAIC_TILES) {
    return <Cover artworkId={artworkIds[0]} alt={name} sizes={sizes} className={className} />;
  }
  return (
    <div className={cn("grid shrink-0 grid-cols-2 overflow-hidden rounded-sm", className)}>
      {artworkIds.map((artworkId) => (
        <Cover key={artworkId} artworkId={artworkId} alt="" sizes="160px" className="aspect-square rounded-none" />
      ))}
    </div>
  );
}
