import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const SettingsPage = lazy(() =>
  import("../../features/settings/SettingsPage").then((module) => ({
    default: module.SettingsPage,
  })),
);

export const Route = createFileRoute("/_app/settings")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <SettingsPage />
    </Suspense>
  ),
});
