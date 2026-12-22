import { createFileRoute } from "@tanstack/react-router";
import { SearchPage } from "../../features/library/SearchPage";

export const Route = createFileRoute("/_app/search")({
  validateSearch: (search: Record<string, unknown>): { q?: string } =>
    typeof search.q === "string" && search.q.length > 0 ? { q: search.q } : {},
  component: SearchRoute,
});

function SearchRoute() {
  const { q } = Route.useSearch();
  return <SearchPage initialQuery={q ?? ""} />;
}
