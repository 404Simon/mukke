import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const AlbumsPage = lazy(() =>
  import("../../features/library/AlbumsPage").then((module) => ({
    default: module.AlbumsPage,
  })),
);

export const Route = createFileRoute("/_app/albums/")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <AlbumsPage />
    </Suspense>
  ),
});
