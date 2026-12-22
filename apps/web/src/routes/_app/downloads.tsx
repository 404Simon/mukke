import { createFileRoute } from "@tanstack/react-router";
import { DownloadsPage } from "../../features/ingest/DownloadsPage";

export const Route = createFileRoute("/_app/downloads")({
  component: DownloadsPage,
});
