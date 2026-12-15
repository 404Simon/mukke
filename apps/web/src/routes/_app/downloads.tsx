import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const DownloadsPage = lazy(() =>
  import("../../features/ingest/DownloadsPage").then((module) => ({
    default: module.DownloadsPage,
  })),
);

export const Route = createFileRoute("/_app/downloads")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <DownloadsPage />
    </Suspense>
  ),
});
