import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const NowPlayingPage = lazy(() =>
  import("../../features/player/NowPlayingPage").then((module) => ({
    default: module.NowPlayingPage,
  })),
);

export const Route = createFileRoute("/_app/now-playing")({
  component: NowPlayingRoute,
});

function NowPlayingRoute() {
  return (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <NowPlayingPage />
    </Suspense>
  );
}
