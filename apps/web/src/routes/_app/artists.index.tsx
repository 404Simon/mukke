import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const ArtistsPage = lazy(() =>
  import("../../features/library/ArtistsPage").then((module) => ({
    default: module.ArtistsPage,
  })),
);

export const Route = createFileRoute("/_app/artists/")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <ArtistsPage />
    </Suspense>
  ),
});
