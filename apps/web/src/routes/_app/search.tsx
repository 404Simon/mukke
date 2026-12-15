import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { RouteSkeleton } from "../../shell/route-skeleton";

const SearchPage = lazy(() =>
  import("../../features/library/SearchPage").then((module) => ({
    default: module.SearchPage,
  })),
);

export const Route = createFileRoute("/_app/search")({
  validateSearch: (search: Record<string, unknown>): { q?: string } =>
    typeof search.q === "string" && search.q.length > 0 ? { q: search.q } : {},
  component: SearchRoute,
});

function SearchRoute() {
  const { q } = Route.useSearch();
  return (
    <Suspense
      fallback={<RouteSkeleton />}
    >
      <SearchPage initialQuery={q ?? ""} />
    </Suspense>
  );
}
