import { useRouter } from "@tanstack/react-router";
import { create } from "zustand";
import type { Playlist } from "../../api/types";

export interface NewPlaylistRequest {
  trackIds?: string[];
  onCreated?: (playlist: Playlist) => void;
}

interface PlaylistDialogState {
  newOpen: boolean;
  trackIds: string[];
  onCreated?: (playlist: Playlist) => void;
  openNewPlaylist: (request?: NewPlaylistRequest) => void;
  closeNewPlaylist: () => void;
}

export const usePlaylistDialogs = create<PlaylistDialogState>((set) => ({
  newOpen: false,
  trackIds: [],
  onCreated: undefined,
  openNewPlaylist: (request) =>
    set({
      newOpen: true,
      trackIds: request?.trackIds ?? [],
      onCreated: request?.onCreated,
    }),
  closeNewPlaylist: () => set({ newOpen: false, trackIds: [], onCreated: undefined }),
}));

export function useNewPlaylist(): () => void {
  const router = useRouter();
  const open = usePlaylistDialogs((state) => state.openNewPlaylist);
  return () =>
    open({ onCreated: (playlist) => router.history.push(`/playlists/${playlist.id}`) });
}
