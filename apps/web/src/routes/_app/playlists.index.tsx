import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const PlaylistsPage = lazy(() =>
  import("../../features/playlists/PlaylistsPage").then((module) => ({
    default: module.PlaylistsPage,
  })),
);

export const Route = createFileRoute("/_app/playlists/")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <PlaylistsPage />
    </Suspense>
  ),
});
