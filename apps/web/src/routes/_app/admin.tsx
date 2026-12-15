import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const AdminLayout = lazy(() =>
  import("../../features/admin/AdminLayout").then((module) => ({
    default: module.AdminLayout,
  })),
);

export const Route = createFileRoute("/_app/admin")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <AdminLayout />
    </Suspense>
  ),
});
