import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const SettingsPage = lazy(() =>
  import("../../features/settings/SettingsPage").then((module) => ({
    default: module.SettingsPage,
  })),
);

export const Route = createFileRoute("/_app/settings")({
  component: () => (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <SettingsPage />
    </Suspense>
  ),
});
