import { api, unwrap } from "../../api/client";
import { Page, PageHeader } from "../../ui/page";
import { FindMoreButton, SuggestionList, useSuggestions, type SuggestionSource } from "./suggestions";

const TASTE: SuggestionSource = {
  fetch: () => unwrap(api.GET("/api/v1/suggestions")),
  refresh: () => unwrap(api.POST("/api/v1/suggestions/refresh")),
};

export function DiscoverPage() {
  const state = useSuggestions(TASTE);
  return (
    <Page id="discover-page" title="Discover">
      <PageHeader title="Discover" meta="New songs that sound like the ones you love.">
        <FindMoreButton state={state} />
      </PageHeader>
      <SuggestionList state={state} emptyHint="Like or play more songs so mukke learns what fits." />
    </Page>
  );
}
