import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const UsersPage = lazy(() =>
  import("../../features/admin/UsersPage").then((module) => ({
    default: module.UsersPage,
  })),
);

export const Route = createFileRoute("/_app/admin/users")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <UsersPage />
    </Suspense>
  ),
});
