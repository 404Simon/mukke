import { useRouter } from "@tanstack/react-router";
import { Disc3, Heart, ListPlus, Music2, Search, Users } from "lucide-react";
import { useEffect } from "react";
import { useSession } from "../../data/session";
import { registerCommand } from "../../shell/registry";
import { openListMenu, runListCommand } from "./list-control";

export function LibraryCommandHost() {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);
  useEffect(() => {
    const disposers = [
      registerCommand({
        id: "library.go-albums",
        title: "Go to albums",
        section: "Navigation",
        keywords: ["library", "records", "music"],
        icon: Disc3,
        run: () => router.history.push("/albums"),
      }),
      registerCommand({
        id: "library.go-artists",
        title: "Go to artists",
        section: "Navigation",
        keywords: ["library", "bands", "people"],
        icon: Users,
        run: () => router.history.push("/artists"),
      }),
      registerCommand({
        id: "library.go-tracks",
        title: "Go to tracks",
        section: "Navigation",
        keywords: ["library", "songs", "table"],
        icon: Music2,
        run: () => router.history.push("/tracks"),
      }),
      registerCommand({
        id: "library.go-search",
        title: "Go to search",
        section: "Navigation",
        keywords: ["library", "find", "filter"],
        icon: Search,
        run: () => router.history.push("/search"),
      }),
    ];
    if (role !== "guest" && role !== undefined) {
      disposers.push(
        registerCommand({
          id: "library.add-playlist",
          title: "Add selection to playlist",
          section: "Library",
          keywords: ["playlist", "add", "selected", "track"],
          icon: ListPlus,
          run: () => {
            openListMenu();
          },
        }),
        registerCommand({
          id: "library.like",
          title: "Like or unlike selection",
          section: "Library",
          keywords: ["heart", "favorite", "selected", "track"],
          icon: Heart,
          run: () => {
            runListCommand("like");
          },
        }),
      );
    }
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [router, role]);
  return null;
}
