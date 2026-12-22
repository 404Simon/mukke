import { useRouter } from "@tanstack/react-router";
import { Disc3, Download, Music2 } from "lucide-react";
import { useEffect } from "react";
import { useSession } from "../../data/session";
import { on } from "../../data/ws";
import { registerCommand, registerKeybinding } from "../../shell/registry";
import { useIngest } from "./store";
import type { IngestKind } from "./types";

export function IngestHost() {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);
  const userId = useSession((state) => state.user?.id ?? null);
  const allowed = role === "admin" || role === "user";

  useEffect(() => {
    const storeApi = useIngest.getState();
    if (!allowed) {
      storeApi.setOwner(null);
      return;
    }
    storeApi.setOwner(userId);
    const disposeJob = on("job", (frame) => {
      useIngest.getState().upsertJob(frame.job);
    });
    const disposeRemoved = on("jobRemoved", (frame) => {
      useIngest.getState().removeJob(frame.id);
    });
    const openDownloads = (query?: string, kind?: IngestKind) => {
      if (window.location.pathname !== "/downloads") router.history.push("/downloads");
      useIngest.getState().requestSearch(query, kind);
    };
    const disposers = [
      registerCommand({
        id: "ingest.go-downloads",
        title: "Add music",
        section: "Navigation",
        keywords: ["import", "upload", "youtube", "music"],
        icon: Download,
        shortcut: "d",
        run: () => openDownloads(),
      }),
      registerCommand({
        id: "ingest.download-song",
        title: "Download song",
        section: "Download",
        icon: Music2,
        withQuery: true,
        run: (query) => openDownloads(query, "song"),
      }),
      registerCommand({
        id: "ingest.download-album",
        title: "Download album",
        section: "Download",
        icon: Disc3,
        withQuery: true,
        run: (query) => openDownloads(query, "album"),
      }),
      registerKeybinding({
        id: "ingest.go-downloads",
        keys: "d",
        scope: "global",
        description: "Add music",
        command: "ingest.go-downloads",
      }),
    ];
    if (!useIngest.getState().loaded && !useIngest.getState().loading) {
      void useIngest.getState().loadJobs(true);
    }
    return () => {
      disposeJob();
      disposeRemoved();
      for (const dispose of disposers) dispose();
    };
  }, [allowed, router, userId]);

  return null;
}
