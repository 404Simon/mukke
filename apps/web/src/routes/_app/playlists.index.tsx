import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const PlaylistsPage = lazy(() =>
  import("../../features/playlists/PlaylistsPage").then((module) => ({
    default: module.PlaylistsPage,
  })),
);

export const Route = createFileRoute("/_app/playlists/")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <PlaylistsPage />
    </Suspense>
  ),
});
