import { createFileRoute } from "@tanstack/react-router";
import { GuestPinsPage } from "../../features/admin/GuestPinsPage";

export const Route = createFileRoute("/_app/admin/guest-pins")({
  component: GuestPinsPage,
});
