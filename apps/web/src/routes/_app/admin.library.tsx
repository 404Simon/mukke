import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const LibraryPage = lazy(() =>
  import("../../features/admin/LibraryPage").then((module) => ({
    default: module.LibraryPage,
  })),
);

export const Route = createFileRoute("/_app/admin/library")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <LibraryPage />
    </Suspense>
  ),
});
