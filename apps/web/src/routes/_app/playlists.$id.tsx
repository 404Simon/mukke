import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const PlaylistPage = lazy(() =>
  import("../../features/playlists/PlaylistPage").then((module) => ({
    default: module.PlaylistPage,
  })),
);

export const Route = createFileRoute("/_app/playlists/$id")({
  component: PlaylistRoute,
});

function PlaylistRoute() {
  const { id } = Route.useParams();
  return (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <PlaylistPage playlistId={id} />
    </Suspense>
  );
}
