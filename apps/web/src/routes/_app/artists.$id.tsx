import { createFileRoute } from "@tanstack/react-router";
import { ArtistPage } from "../../features/library/ArtistPage";

export const Route = createFileRoute("/_app/artists/$id")({
  component: ArtistRoute,
});

function ArtistRoute() {
  const { id } = Route.useParams();
  return <ArtistPage artistId={id} />;
}
