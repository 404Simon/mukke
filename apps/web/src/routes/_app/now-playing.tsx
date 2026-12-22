import { createFileRoute } from "@tanstack/react-router";
import { NowPlayingPage } from "../../features/player/NowPlayingPage";

export const Route = createFileRoute("/_app/now-playing")({
  component: NowPlayingPage,
});
