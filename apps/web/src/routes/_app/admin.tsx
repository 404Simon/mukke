import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const AdminLayout = lazy(() =>
  import("../../features/admin/AdminLayout").then((module) => ({
    default: module.AdminLayout,
  })),
);

export const Route = createFileRoute("/_app/admin")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <AdminLayout />
    </Suspense>
  ),
});
