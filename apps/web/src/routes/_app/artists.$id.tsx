import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const ArtistPage = lazy(() =>
  import("../../features/library/ArtistPage").then((module) => ({
    default: module.ArtistPage,
  })),
);

export const Route = createFileRoute("/_app/artists/$id")({
  component: ArtistRoute,
});

function ArtistRoute() {
  const { id } = Route.useParams();
  return (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <ArtistPage artistId={id} />
    </Suspense>
  );
}
