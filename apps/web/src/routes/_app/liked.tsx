import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const LikedPage = lazy(() =>
  import("../../features/playlists/LikedPage").then((module) => ({
    default: module.LikedPage,
  })),
);

export const Route = createFileRoute("/_app/liked")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <LikedPage />
    </Suspense>
  ),
});
