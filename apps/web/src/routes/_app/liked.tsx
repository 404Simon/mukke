import { createFileRoute } from "@tanstack/react-router";
import { LikedPage } from "../../features/playlists/LikedPage";

export const Route = createFileRoute("/_app/liked")({
  component: LikedPage,
});
