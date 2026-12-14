import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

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
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <NowPlayingPage />
    </Suspense>
  );
}
