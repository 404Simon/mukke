import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const HistoryPage = lazy(() =>
  import("../../features/playlists/HistoryPage").then((module) => ({
    default: module.HistoryPage,
  })),
);

export const Route = createFileRoute("/_app/history")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <HistoryPage />
    </Suspense>
  ),
});
