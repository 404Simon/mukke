import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const TracksPage = lazy(() =>
  import("../../features/library/TracksPage").then((module) => ({
    default: module.TracksPage,
  })),
);

export const Route = createFileRoute("/_app/tracks")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <TracksPage />
    </Suspense>
  ),
});
