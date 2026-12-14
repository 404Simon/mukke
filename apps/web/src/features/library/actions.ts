import type { LikeKind } from "../../api/types";
import { player } from "../../audio";
import { store } from "../../data/store";
import { setLike } from "../playlists";

export function playTrackIds(
  trackIds: readonly string[],
  index = 0,
  contextLabel?: string,
): void {
  if (trackIds.length === 0) return;
  player.setShuffle(false);
  player.playQueue([...trackIds], index, contextLabel);
}

export function shuffleTrackIds(trackIds: readonly string[], contextLabel?: string): void {
  if (trackIds.length === 0) return;
  player.setShuffle(true);
  player.playQueue([...trackIds], 0, contextLabel);
}

export function playNextIds(trackIds: readonly string[]): void {
  if (trackIds.length === 0) return;
  player.enqueue([...trackIds], "next");
}

export function queueIds(trackIds: readonly string[]): void {
  if (trackIds.length === 0) return;
  player.enqueue([...trackIds], "last");
}

export function toggleLikeIds(kind: LikeKind, ids: readonly string[]): void {
  if (ids.length === 0) return;
  const next = !ids.every((id) => store.isLiked(kind, id));
  for (const id of ids) void setLike(kind, id, next);
}
