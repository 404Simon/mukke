import { createFileRoute } from "@tanstack/react-router";
import { AlbumPage } from "../../features/library/AlbumPage";

export const Route = createFileRoute("/_app/albums/$id")({
  component: AlbumRoute,
});

function AlbumRoute() {
  const { id } = Route.useParams();
  return <AlbumPage albumId={id} />;
}
