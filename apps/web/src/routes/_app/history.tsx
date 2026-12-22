import { createFileRoute } from "@tanstack/react-router";
import { HistoryPage } from "../../features/playlists/HistoryPage";

export const Route = createFileRoute("/_app/history")({
  component: HistoryPage,
});
