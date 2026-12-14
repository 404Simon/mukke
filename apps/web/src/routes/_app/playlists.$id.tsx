import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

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
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <PlaylistPage playlistId={id} />
    </Suspense>
  );
}
