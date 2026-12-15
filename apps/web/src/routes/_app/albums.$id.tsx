import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const AlbumPage = lazy(() =>
  import("../../features/library/AlbumPage").then((module) => ({
    default: module.AlbumPage,
  })),
);

export const Route = createFileRoute("/_app/albums/$id")({
  component: AlbumRoute,
});

function AlbumRoute() {
  const { id } = Route.useParams();
  return (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <AlbumPage albumId={id} />
    </Suspense>
  );
}
