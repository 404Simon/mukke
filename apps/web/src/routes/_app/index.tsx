import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const HomePage = lazy(() =>
  import("../../features/library/HomePage").then((module) => ({
    default: module.HomePage,
  })),
);

export const Route = createFileRoute("/_app/")({
  component: () => (
    <Suspense
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <HomePage />
    </Suspense>
  ),
});
