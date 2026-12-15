import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const HistoryPage = lazy(() =>
  import("../../features/playlists/HistoryPage").then((module) => ({
    default: module.HistoryPage,
  })),
);

export const Route = createFileRoute("/_app/history")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <HistoryPage />
    </Suspense>
  ),
});
