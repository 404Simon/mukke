import { createFileRoute } from "@tanstack/react-router";
import { AlbumsPage } from "../../features/library/AlbumsPage";

export const Route = createFileRoute("/_app/albums/")({
  component: AlbumsPage,
});
