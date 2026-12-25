import { useRouter } from "@tanstack/react-router";
import { AudioLines, Disc3, Heart, ListEnd, ListStart, Play, Radio, UserRound } from "lucide-react";
import type { ReactNode } from "react";
import { useSession } from "../../data/session";
import { store, useEntityVersion } from "../../data/store";
import { ContextMenuItem, ContextMenuSeparator } from "../../ui/context-menu";
import { AddToPlaylistMenuItems } from "../playlists/AddToPlaylistMenuItems";
import { startRadio, useSimilarityAvailable } from "./similar";
import { playNextIds, queueIds, toggleLikeIds } from "./actions";

export function TrackMenuItems({
  trackIds,
  onPlay,
  children,
}: {
  trackIds: string[];
  onPlay: () => void;
  children?: ReactNode;
}) {
  const router = useRouter();
  const guest = useSession((state) => state.user?.role === "guest");
  const similarity = useSimilarityAvailable();
  useEntityVersion("likes");
  const track = store.getTrack(trackIds[0] ?? "");
  const artistId = track?.artistIds[0];
  const liked = trackIds.every((id) => store.isLiked("track", id));
  return (
    <>
      <ContextMenuItem onClick={onPlay}>
        <Play className="size-(--icon)" />
        Play
      </ContextMenuItem>
      <ContextMenuItem onClick={() => playNextIds(trackIds)}>
        <ListStart className="size-(--icon)" />
        Play next
      </ContextMenuItem>
      <ContextMenuItem onClick={() => queueIds(trackIds)}>
        <ListEnd className="size-(--icon)" />
        Add to queue
      </ContextMenuItem>
      {similarity && (
        <ContextMenuItem onClick={() => void startRadio(trackIds, track?.title ?? "Selection")}>
          <Radio className="size-(--icon)" />
          Start radio
        </ContextMenuItem>
      )}
      {similarity && track !== undefined && trackIds.length === 1 && (
        <ContextMenuItem onClick={() => router.history.push(`/similar/${track.id}`)}>
          <AudioLines className="size-(--icon)" />
          Find similar songs
        </ContextMenuItem>
      )}
      <ContextMenuSeparator />
      {!guest && (
        <>
          <AddToPlaylistMenuItems trackIds={trackIds} />
          <ContextMenuItem onClick={() => toggleLikeIds("track", trackIds)}>
            <Heart className="size-(--icon)" />
            {liked ? "Unlike" : "Like"}
          </ContextMenuItem>
          <ContextMenuSeparator />
        </>
      )}
      {track !== undefined && (
        <ContextMenuItem onClick={() => router.history.push(`/albums/${track.albumId}`)}>
          <Disc3 className="size-(--icon)" />
          Go to album
        </ContextMenuItem>
      )}
      {artistId !== undefined && (
        <ContextMenuItem onClick={() => router.history.push(`/artists/${artistId}`)}>
          <UserRound className="size-(--icon)" />
          Go to artist
        </ContextMenuItem>
      )}
      {children}
    </>
  );
}
