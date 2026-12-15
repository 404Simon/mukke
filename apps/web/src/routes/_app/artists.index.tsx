import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const ArtistsPage = lazy(() =>
  import("../../features/library/ArtistsPage").then((module) => ({
    default: module.ArtistsPage,
  })),
);

export const Route = createFileRoute("/_app/artists/")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <ArtistsPage />
    </Suspense>
  ),
});
