import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const GuestPinsPage = lazy(() =>
  import("../../features/admin/GuestPinsPage").then((module) => ({
    default: module.GuestPinsPage,
  })),
);

export const Route = createFileRoute("/_app/admin/guest-pins")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <GuestPinsPage />
    </Suspense>
  ),
});
