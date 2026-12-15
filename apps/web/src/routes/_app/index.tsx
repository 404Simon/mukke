import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const HomePage = lazy(() =>
  import("../../features/library/HomePage").then((module) => ({
    default: module.HomePage,
  })),
);

export const Route = createFileRoute("/_app/")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <HomePage />
    </Suspense>
  ),
});
