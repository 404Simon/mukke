import { createFileRoute } from "@tanstack/react-router";
import { TracksPage } from "../../features/library/TracksPage";

export const Route = createFileRoute("/_app/tracks")({
  component: TracksPage,
});
