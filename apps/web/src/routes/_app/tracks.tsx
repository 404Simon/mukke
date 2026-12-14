import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const TracksPage = lazy(() =>
  import("../../features/library/TracksPage").then((module) => ({
    default: module.TracksPage,
  })),
);

export const Route = createFileRoute("/_app/tracks")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <TracksPage />
    </Suspense>
  ),
});
