import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const DownloadsPage = lazy(() =>
  import("../../features/ingest/DownloadsPage").then((module) => ({
    default: module.DownloadsPage,
  })),
);

export const Route = createFileRoute("/_app/downloads")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <DownloadsPage />
    </Suspense>
  ),
});
