import { createFileRoute } from "@tanstack/react-router";
import { LibraryPage } from "../../features/admin/LibraryPage";

export const Route = createFileRoute("/_app/admin/library")({
  component: LibraryPage,
});
