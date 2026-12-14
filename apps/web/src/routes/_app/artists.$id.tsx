import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const ArtistPage = lazy(() =>
  import("../../features/library/ArtistPage").then((module) => ({
    default: module.ArtistPage,
  })),
);

export const Route = createFileRoute("/_app/artists/$id")({
  component: ArtistRoute,
});

function ArtistRoute() {
  const { id } = Route.useParams();
  return (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <ArtistPage artistId={id} />
    </Suspense>
  );
}
