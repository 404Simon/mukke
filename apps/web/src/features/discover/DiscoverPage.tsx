import { Link } from "@tanstack/react-router";
import { Compass, Pause, Play, Plus, RefreshCw, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, unwrap } from "../../api/client";
import type { components } from "../../api/schema";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { Spinner } from "../../ui/spinner";
import { Swipeable } from "../../ui/swipeable";
import { toast } from "../../ui/toast";
import { Thumbnail } from "../ingest/Thumbnail";
import { usePreview, type Preview } from "./preview";

type Suggestion = components["schemas"]["Suggestion"];
type Suggestions = components["schemas"]["Suggestions"];

const POLL_MS = 5000;

function Because({ trackId }: { trackId: string }) {
  const track = useTrack(trackId);
  if (track === undefined) return null;
  return (
    <p className="truncate text-sm text-muted-foreground">
      Because you like{" "}
      <Link to="/albums/$id" params={{ id: track.albumId }} className="hover:text-foreground hover:underline">
        {track.title}
      </Link>
    </p>
  );
}

function SuggestionRow({
  suggestion,
  preview,
  onAdd,
  onDismiss,
}: {
  suggestion: Suggestion;
  preview: Preview;
  onAdd: () => void;
  onDismiss: () => void;
}) {
  const { id, title, artists } = suggestion;
  const playing = preview.playingId === id;
  const Icon = playing ? Pause : Play;
  return (
    <Swipeable right={{ icon: Plus, dismisses: true, run: onAdd }} left={{ icon: X, dismisses: true, run: onDismiss }}>
      <div
        data-testid="suggestion"
        className="appear mx-2 flex items-center gap-3 rounded-lg px-2 py-2 hover:bg-foreground/7 @2xl:mx-4 @2xl:gap-4 @2xl:px-3"
      >
        <button
          type="button"
          aria-label={playing ? `Stop ${title}` : `Preview ${title}`}
          onClick={() => preview.toggle(id)}
          className="group relative size-16 shrink-0 cursor-pointer overflow-hidden rounded-md text-white"
        >
          <Thumbnail src={suggestion.thumbnailUrl} alt="" className="size-full" />
          <span className="absolute inset-0 grid place-items-center bg-black/40">
            <Icon key={String(playing)} className="appear size-6 fill-current" />
          </span>
        </button>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{title}</p>
          <p className="truncate text-sm">{artists.join(", ")}</p>
          <Because trackId={suggestion.because} />
        </div>
        <Button size="icon" aria-label={`Add ${title} to the library`} title="Add to library" onClick={onAdd}>
          <Plus />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          aria-label={`Not interested in ${title}`}
          title="Not interested"
          className="text-muted-foreground"
          onClick={onDismiss}
        >
          <X />
        </Button>
      </div>
    </Swipeable>
  );
}

function useSuggestions() {
  const [suggestions, setSuggestions] = useState<Suggestions | null>(null);
  const [error, setError] = useState<string | null>(null);
  const working = suggestions?.working === true;

  const load = useCallback(async () => {
    try {
      setSuggestions(await unwrap(api.GET("/api/v1/suggestions")));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Please try again.");
    }
  }, []);

  useEffect(() => {
    void load();
    if (!working) return;
    const timer = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [load, working]);

  const remove = (id: string) => {
    setSuggestions((current) =>
      current === null ? null : { ...current, items: current.items.filter((item) => item.id !== id) },
    );
  };
  return { suggestions, error, load, remove };
}

export function DiscoverPage() {
  const { suggestions, error, load, remove } = useSuggestions();
  const preview = usePreview();

  async function answer({ id, title }: Suggestion, action: () => Promise<unknown>, done?: string) {
    if (preview.playingId === id) preview.stop();
    remove(id);
    try {
      await action();
      if (done !== undefined) toast({ title: done, description: title });
    } catch (cause) {
      toast({ title: cause instanceof Error ? cause.message : "Please try again" });
      await load();
    }
  }

  async function refresh() {
    try {
      await unwrap(api.POST("/api/v1/suggestions/refresh"));
      await load();
    } catch (cause) {
      toast({ title: cause instanceof Error ? cause.message : "Please try again" });
    }
  }

  const working = suggestions?.working === true;
  return (
    <Page id="discover-page" title="Discover">
      <PageHeader title="Discover" meta="New songs that sound like the ones you love.">
        <Button variant="outline" disabled={suggestions === null || working} onClick={() => void refresh()}>
          {working ? <Spinner /> : <RefreshCw />}
          {working ? "Listening" : "Find more"}
        </Button>
      </PageHeader>
      {error !== null ? (
        <EmptyState
          title="Couldn't load suggestions"
          description={error}
          action={<Button onClick={() => void load()}>Try again</Button>}
        />
      ) : suggestions === null ? (
        <div className="grid place-items-center py-16">
          <Spinner />
        </div>
      ) : suggestions.items.length === 0 ? (
        <EmptyState
          icon={<Compass />}
          title={working ? "Listening to new music" : "Nothing close enough"}
          description={
            working
              ? "This takes a few minutes. You can leave this page."
              : "Like or play more songs so mukke learns what fits."
          }
        />
      ) : (
        suggestions.items.map((suggestion) => (
          <SuggestionRow
            key={suggestion.id}
            suggestion={suggestion}
            preview={preview}
            onAdd={() =>
              void answer(
                suggestion,
                () => unwrap(api.POST("/api/v1/suggestions/{id}/add", { params: { path: { id: suggestion.id } } })),
                "Adding to your library",
              )
            }
            onDismiss={() =>
              void answer(suggestion, () =>
                unwrap(api.DELETE("/api/v1/suggestions/{id}", { params: { path: { id: suggestion.id } } })),
              )
            }
          />
        ))
      )}
    </Page>
  );
}
