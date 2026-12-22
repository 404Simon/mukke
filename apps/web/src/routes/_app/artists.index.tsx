import { createFileRoute } from "@tanstack/react-router";
import { ArtistsPage } from "../../features/library/ArtistsPage";

export const Route = createFileRoute("/_app/artists/")({
  component: ArtistsPage,
});
