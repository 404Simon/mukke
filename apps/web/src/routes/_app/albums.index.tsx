import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const AlbumsPage = lazy(() =>
  import("../../features/library/AlbumsPage").then((module) => ({
    default: module.AlbumsPage,
  })),
);

export const Route = createFileRoute("/_app/albums/")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <AlbumsPage />
    </Suspense>
  ),
});
