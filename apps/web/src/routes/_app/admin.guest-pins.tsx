import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const GuestPinsPage = lazy(() =>
  import("../../features/admin/GuestPinsPage").then((module) => ({
    default: module.GuestPinsPage,
  })),
);

export const Route = createFileRoute("/_app/admin/guest-pins")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <GuestPinsPage />
    </Suspense>
  ),
});
