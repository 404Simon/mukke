import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const LikedPage = lazy(() =>
  import("../../features/playlists/LikedPage").then((module) => ({
    default: module.LikedPage,
  })),
);

export const Route = createFileRoute("/_app/liked")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <LikedPage />
    </Suspense>
  ),
});
