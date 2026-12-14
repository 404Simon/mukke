import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const AlbumPage = lazy(() =>
  import("../../features/library/AlbumPage").then((module) => ({
    default: module.AlbumPage,
  })),
);

export const Route = createFileRoute("/_app/albums/$id")({
  component: AlbumRoute,
});

function AlbumRoute() {
  const { id } = Route.useParams();
  return (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <AlbumPage albumId={id} />
    </Suspense>
  );
}
