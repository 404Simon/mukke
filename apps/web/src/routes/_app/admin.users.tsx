import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const UsersPage = lazy(() =>
  import("../../features/admin/UsersPage").then((module) => ({
    default: module.UsersPage,
  })),
);

export const Route = createFileRoute("/_app/admin/users")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <UsersPage />
    </Suspense>
  ),
});
