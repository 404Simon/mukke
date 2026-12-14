import { History, Heart, ListMusic, ListPlus } from "lucide-react";
import { useRouter } from "@tanstack/react-router";
import { useEffect } from "react";
import { useSession } from "../../data/session";
import { registerCommand } from "../../shell/registry";
import { NewPlaylistDialogHost } from "./NewPlaylistDialog";
import { usePlaylistDialogs } from "./playlist-dialogs";

export function PlaylistCommandHost() {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);

  useEffect(() => {
    if (role !== "admin" && role !== "user") return;
    const openNew = () =>
      usePlaylistDialogs.getState().openNewPlaylist({
        onCreated: (playlist) => router.history.push(`/playlists/${playlist.id}`),
      });
    const disposers = [
      registerCommand({
        id: "playlists.new",
        title: "New playlist",
        section: "Playlists",
        keywords: ["create", "list", "add"],
        icon: ListPlus,
        run: openNew,
      }),
      registerCommand({
        id: "playlists.go-all",
        title: "Go to playlists",
        section: "Navigation",
        keywords: ["lists", "music"],
        icon: ListMusic,
        run: () => router.history.push("/playlists"),
      }),
      registerCommand({
        id: "playlists.go-liked",
        title: "Go to liked",
        section: "Navigation",
        keywords: ["favorites", "hearts", "songs"],
        icon: Heart,
        run: () => router.history.push("/liked"),
      }),
      registerCommand({
        id: "playlists.go-history",
        title: "Go to history",
        section: "Navigation",
        keywords: ["recent", "played", "stats"],
        icon: History,
        run: () => router.history.push("/history"),
      }),
    ];
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [role, router]);

  return <NewPlaylistDialogHost />;
}
