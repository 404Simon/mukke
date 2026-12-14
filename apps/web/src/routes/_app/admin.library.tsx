import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const LibraryPage = lazy(() =>
  import("../../features/admin/LibraryPage").then((module) => ({
    default: module.LibraryPage,
  })),
);

export const Route = createFileRoute("/_app/admin/library")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <LibraryPage />
    </Suspense>
  ),
});
