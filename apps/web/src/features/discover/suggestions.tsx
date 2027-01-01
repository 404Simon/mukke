import { Link } from "@tanstack/react-router";
import { Compass, Pause, Play, Plus, RefreshCw, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, unwrap } from "../../api/client";
import type { components } from "../../api/schema";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { Swipeable } from "../../ui/swipeable";
import { toast } from "../../ui/toast";
import { Thumbnail } from "../ingest/Thumbnail";
import { usePreview, type Preview } from "./preview";

type Suggestion = components["schemas"]["Suggestion"];
type Suggestions = components["schemas"]["Suggestions"];

const POLL_MS = 5000;

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : "Please try again.";
}

export interface SuggestionSource {
  fetch: () => Promise<Suggestions>;
  refresh: () => Promise<unknown>;
}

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
  seedId,
  preview,
  onAdd,
  onDismiss,
}: {
  suggestion: Suggestion;
  seedId?: string;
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
        className="appear mx-2 flex items-center gap-3 rounded-lg px-2 py-2 hover:bg-hover @2xl:mx-4 @2xl:gap-4 @2xl:px-3"
      >
        <button
          type="button"
          aria-label={playing ? `Stop ${title}` : `Preview ${title}`}
          onClick={() => preview.toggle(id)}
          className="group relative size-16 shrink-0 cursor-pointer overflow-hidden rounded-md text-white"
        >
          <Thumbnail src={suggestion.thumbnailUrl} alt="" className="size-full" />
          <span className="absolute inset-0 grid place-items-center bg-black/40 group-hover:bg-black/15">
            <Icon key={String(playing)} className="appear size-6 fill-current" />
          </span>
        </button>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{title}</p>
          <p className="truncate text-sm">{artists.join(", ")}</p>
          {suggestion.because !== seedId && <Because trackId={suggestion.because} />}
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

export function useSuggestions(source: SuggestionSource) {
  const [suggestions, setSuggestions] = useState<Suggestions | null>(null);
  const [error, setError] = useState<string | null>(null);
  const working = suggestions?.working === true;

  const load = useCallback(async () => {
    try {
      setSuggestions(await source.fetch());
      setError(null);
    } catch (cause) {
      setError(messageOf(cause));
    }
  }, [source]);

  useEffect(() => {
    void load();
    if (!working) return;
    const timer = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [load, working]);

  const refresh = async () => {
    try {
      await source.refresh();
      await load();
    } catch (cause) {
      toast({ title: messageOf(cause) });
    }
  };
  const remove = (id: string) => {
    setSuggestions((current) =>
      current === null ? null : { ...current, items: current.items.filter((item) => item.id !== id) },
    );
  };
  return { suggestions, error, working, load, refresh, remove };
}

type SuggestionsState = ReturnType<typeof useSuggestions>;

export function FindMoreButton({ state }: { state: SuggestionsState }) {
  const { suggestions, working, refresh } = state;
  return (
    <Button variant="outline" disabled={suggestions === null || working} onClick={() => void refresh()}>
      {working ? <Spinner /> : <RefreshCw />}
      {working ? "Listening" : "Find more"}
    </Button>
  );
}

export function SuggestionList({
  state,
  seedId,
  emptyHint,
}: {
  state: SuggestionsState;
  seedId?: string;
  emptyHint: string;
}) {
  const { suggestions, error, working, load, remove } = state;
  const preview = usePreview();

  async function answer({ id, title }: Suggestion, action: () => Promise<unknown>, done?: string) {
    if (preview.playingId === id) preview.stop();
    remove(id);
    try {
      await action();
      if (done !== undefined) toast({ title: done, description: title });
    } catch (cause) {
      toast({ title: messageOf(cause) });
      await load();
    }
  }

  if (error !== null) {
    return (
      <EmptyState
        title="Couldn't load suggestions"
        description={error}
        action={<Button onClick={() => void load()}>Try again</Button>}
      />
    );
  }
  if (suggestions === null) {
    return (
      <div className="grid place-items-center py-16">
        <Spinner />
      </div>
    );
  }
  if (suggestions.items.length === 0) {
    return (
      <EmptyState
        icon={<Compass />}
        title={working ? "Listening to new music" : "Nothing close enough"}
        description={working ? "This takes a few minutes. You can leave this page." : emptyHint}
      />
    );
  }
  return suggestions.items.map((suggestion) => {
    const params = { params: { path: { id: suggestion.id } } };
    return (
      <SuggestionRow
        key={suggestion.id}
        suggestion={suggestion}
        seedId={seedId}
        preview={preview}
        onAdd={() =>
          void answer(
            suggestion,
            () => unwrap(api.POST("/api/v1/suggestions/{id}/add", params)),
            "Adding to your library",
          )
        }
        onDismiss={() =>
          void answer(suggestion, () => unwrap(api.DELETE("/api/v1/suggestions/{id}", params)))
        }
      />
    );
  });
}
