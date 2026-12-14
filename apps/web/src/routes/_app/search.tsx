import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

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
      fallback={
        <div className="grid h-full place-items-center">
          <Spinner />
        </div>
      }
    >
      <SearchPage initialQuery={q ?? ""} />
    </Suspense>
  );
}
