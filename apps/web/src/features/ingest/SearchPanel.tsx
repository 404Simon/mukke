import { useRouter } from "@tanstack/react-router";
import { Check, Download, Link2, Music2, Search, X } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { api, unwrap } from "../../api/client";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "../../ui/dialog";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import {
  errorMessage,
  formatDuration,
  looksLikeUrl,
} from "./helpers";
import { useIngest } from "./store";
import { Thumbnail } from "./Thumbnail";
import type {
  IngestAlbumTrack,
  IngestKind,
  IngestSearchResult,
} from "./types";

type Mode = "search" | "import";

function InLibraryLink({ result }: { result: IngestSearchResult }) {
  const router = useRouter();
  const trackId = result.inLibrary?.trackId ?? "";
  const track = useTrack(trackId);
  if (result.inLibrary === null || result.inLibrary === undefined) return null;
  const albumId = result.inLibrary.albumId ?? track?.albumId ?? null;
  const className =
    "inline-flex shrink-0 items-center gap-1 rounded-full border border-border bg-muted px-2 py-0.5 text-[11px] font-medium text-muted-foreground hover:text-foreground";
  if (albumId === null) {
    return (
      <span data-testid="in-library-badge" className={className}>
        In library
      </span>
    );
  }
  const href = `/albums/${albumId}`;
  return (
    <a
      data-testid="in-library-badge"
      href={href}
      className={className}
      onClick={(event) => {
        event.preventDefault();
        event.stopPropagation();
        router.history.push(href);
      }}
    >
      In library
    </a>
  );
}

function modeButtonClass(active: boolean): string {
  return cn(
    "inline-flex h-(--control-h) cursor-pointer items-center rounded-[var(--radius-sm)] px-2.5 text-xs font-medium",
    active
      ? "bg-background text-foreground shadow-xs"
      : "text-muted-foreground hover:text-foreground",
  );
}

export function SearchPanel({ playlistId }: { playlistId: string | null }) {
  const createJob = useIngest((state) => state.createJob);
  const searchRequest = useIngest((state) => state.searchRequest);
  const [mode, setMode] = useState<Mode>("search");
  const [kind, setKind] = useState<IngestKind>("song");
  const [query, setQuery] = useState("");
  const [url, setUrl] = useState("");
  const [results, setResults] = useState<IngestSearchResult[]>([]);
  const [searchedFor, setSearchedFor] = useState<string | null>(null);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [queuedKeys, setQueuedKeys] = useState<ReadonlySet<string>>(() => new Set());
  const [preview, setPreview] = useState<IngestSearchResult | null>(null);
  const [albumTracks, setAlbumTracks] = useState<IngestAlbumTrack[] | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const trimmedQuery = query.trim();

  useEffect(() => {
    if (!useIngest.getState().loaded && !useIngest.getState().loading) {
      void useIngest.getState().loadJobs(true);
    }
  }, []);

  useEffect(() => {
    if (searchRequest.nonce === 0) return;
    setMode("search");
    if (searchRequest.kind !== undefined) setKind(searchRequest.kind);
    if (searchRequest.query !== undefined) setQuery(searchRequest.query);
    const frame = requestAnimationFrame(() => {
      document.getElementById("ingest-search-input")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [searchRequest]);

  useEffect(() => {
    if (mode !== "search" || trimmedQuery.length === 0) {
      setResults([]);
      setSearchedFor(null);
      setSearching(false);
      setError(null);
      return;
    }
    let cancelled = false;
    setSearching(true);
    setError(null);
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const data = await unwrap(
            api.GET("/api/v1/ingest/search", {
              params: { query: { q: trimmedQuery, kind } },
            }),
          );
          if (cancelled) return;
          setResults(data);
          setSearchedFor(trimmedQuery);
        } catch (cause) {
          if (cancelled) return;
          setResults([]);
          setSearchedFor(trimmedQuery);
          setError(errorMessage(cause, "Couldn't search"));
        } finally {
          if (!cancelled) setSearching(false);
        }
      })();
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [trimmedQuery, kind, mode]);

  useEffect(() => {
    if (preview === null) {
      setAlbumTracks(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return;
    }
    let cancelled = false;
    setAlbumTracks(null);
    setPreviewError(null);
    setPreviewLoading(true);
    void (async () => {
      try {
        const tracks = await unwrap(
          api.GET("/api/v1/ingest/albums/{sourceId}", {
            params: { path: { sourceId: preview.sourceId } },
          }),
        );
        if (cancelled) return;
        setAlbumTracks(tracks);
      } catch (cause) {
        if (cancelled) return;
        setPreviewError(errorMessage(cause, "Couldn't load album tracks"));
      } finally {
        if (!cancelled) setPreviewLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [preview]);

  function handleQueryChange(value: string) {
    if (looksLikeUrl(value)) {
      setQuery("");
      setUrl(value.trim());
      setMode("import");
      requestAnimationFrame(() => {
        document.getElementById("ingest-import-url")?.focus();
      });
      return;
    }
    setQuery(value);
  }

  async function startDownload(
    source: { type: "ytmusic"; kind: IngestKind; sourceId: string } | { type: "url"; url: string },
    key: string,
    onDone?: () => void,
  ) {
    if (busyKey !== null) return;
    setBusyKey(key);
    const job = await createJob(source, playlistId);
    setBusyKey(null);
    if (job === null) return;
    setQueuedKeys((current) => new Set(current).add(key));
    onDone?.();
  }

  async function startSearchResult(result: IngestSearchResult) {
    if (result.kind === "song") {
      await startDownload(
        { type: "ytmusic", kind: "song", sourceId: result.sourceId },
        `song:${result.sourceId}`,
      );
    } else {
      setPreview(result);
    }
  }

  function submitSearch(event: FormEvent) {
    event.preventDefault();
    if (trimmedQuery.length === 0 || searchedFor !== trimmedQuery) return;
    const first = results[0];
    if (first !== undefined) void startSearchResult(first);
  }

  async function submitImport(event: FormEvent) {
    event.preventDefault();
    const trimmed = url.trim();
    if (trimmed.length === 0) return;
    await startDownload({ type: "url", url: trimmed }, "import", () => setUrl(""));
  }

  async function downloadAlbum(result: IngestSearchResult) {
    await startDownload(
      { type: "ytmusic", kind: "album", sourceId: result.sourceId },
      `album:${result.sourceId}`,
      () => setPreview(null),
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <div
          role="group"
          aria-label="Ingest mode"
          className="inline-flex h-[calc(var(--control-h)+8px)] items-center gap-0.5 rounded-[var(--control-radius)] bg-muted p-0.5"
        >
          <button
            type="button"
            className={modeButtonClass(mode === "search")}
            aria-pressed={mode === "search"}
            onClick={() => setMode("search")}
          >
            Search
          </button>
          <button
            type="button"
            className={modeButtonClass(mode === "import")}
            aria-pressed={mode === "import"}
            onClick={() => setMode("import")}
          >
            Import URL
          </button>
        </div>
        {mode === "search" && (
          <div
            role="group"
            aria-label="Search kind"
            className="inline-flex h-[calc(var(--control-h)+8px)] items-center gap-0.5 rounded-[var(--control-radius)] bg-muted p-0.5"
          >
            <button
              type="button"
              className={modeButtonClass(kind === "song")}
              aria-pressed={kind === "song"}
              onClick={() => setKind("song")}
            >
              Songs
            </button>
            <button
              type="button"
              className={modeButtonClass(kind === "album")}
              aria-pressed={kind === "album"}
              onClick={() => setKind("album")}
            >
              Albums
            </button>
          </div>
        )}
      </div>

      {mode === "search" ? (
        <form onSubmit={submitSearch} className="flex items-center gap-2">
          <div className="relative min-w-0 flex-1">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              id="ingest-search-input"
              type="search"
              enterKeyHint="search"
              autoCapitalize="none"
              autoComplete="off"
              aria-label="Search YouTube Music"
              placeholder={
                kind === "song" ? "Search songs on YouTube Music" : "Search albums on YouTube Music"
              }
              className="pr-11 pl-8"
              value={query}
              onChange={(event) => handleQueryChange(event.target.value)}
            />
            {query.length > 0 && (
              <button
                type="button"
                aria-label="Clear search"
                className="absolute top-1/2 right-1 inline-flex min-h-(--control-h) min-w-(--control-h) -translate-y-1/2 cursor-pointer items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground after:absolute after:top-1/2 after:left-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']"
                onClick={() => {
                  setQuery("");
                  document.getElementById("ingest-search-input")?.focus();
                }}
              >
                <X className="size-3.5" />
              </button>
            )}
          </div>
        </form>
      ) : (
        <form onSubmit={(event) => void submitImport(event)} className="flex items-center gap-2">
          <div className="relative min-w-0 flex-1">
            <Link2 className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              id="ingest-import-url"
              type="url"
              inputMode="url"
              enterKeyHint="go"
              autoCapitalize="none"
              autoCorrect="off"
              aria-label="Import URL"
              placeholder="Paste any URL yt-dlp supports"
              className="pl-8"
              value={url}
              onChange={(event) => setUrl(event.target.value)}
            />
          </div>
          <Button
            type="submit"
            disabled={url.trim().length === 0 || busyKey === "import"}
          >
            {busyKey === "import" ? <Spinner /> : <Download className="size-4" />}
            Import
          </Button>
        </form>
      )}

      {mode === "search" && trimmedQuery.length > 0 && (
        <div className="flex max-h-[42vh] flex-col gap-1.5 overflow-auto">
          {searching && results.length === 0 && (
            <div className="flex items-center gap-2 px-1 py-2 text-sm text-muted-foreground">
              <Spinner />
              Searching…
            </div>
          )}
          {error !== null && (
            <p role="alert" className="px-1 py-2 text-sm text-red-600 dark:text-red-400">
              {error}
            </p>
          )}
          {!searching && error === null && searchedFor === trimmedQuery && results.length === 0 && (
            <p className="px-1 py-2 text-sm text-muted-foreground">No results for “{trimmedQuery}”.</p>
          )}
          {results.map((result) => {
            const badge = <InLibraryLink result={result} />;
            const key = `${result.kind}:${result.sourceId}`;
            const busy = busyKey === key;
            const queued = queuedKeys.has(key);
            const meta =
              result.kind === "song"
                ? [
                    result.album,
                    result.year === null || result.year === undefined ? null : String(result.year),
                    result.durationMs === null || result.durationMs === undefined
                      ? null
                      : formatDuration(result.durationMs),
                  ]
                : [
                    result.year === null || result.year === undefined ? null : String(result.year),
                    result.trackCount === null || result.trackCount === undefined
                      ? null
                      : `${result.trackCount} ${result.trackCount === 1 ? "track" : "tracks"}`,
                  ];
            return (
              <div
                key={key}
                data-testid="search-result"
                data-kind={result.kind}
                data-source-id={result.sourceId}
                className="flex items-center gap-2 rounded-[var(--radius-md)] border border-border bg-card p-2 shadow-xs"
              >
                <button
                  type="button"
                  aria-label={
                    result.kind === "song"
                      ? `Download ${result.title}`
                      : `Preview ${result.title}`
                  }
                  disabled={busy || queued}
                  className="relative flex min-h-(--control-h) min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-[var(--radius-sm)] p-1 text-left outline-none enabled:hover:bg-accent/60 focus-visible:ring-2 focus-visible:ring-ring/30 disabled:cursor-default after:absolute after:top-1/2 after:left-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']"
                  onClick={() => void startSearchResult(result)}
                >
                  <Thumbnail
                    src={result.thumbnailUrl}
                    alt={result.title}
                    className="size-12"
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{result.title}</p>
                    <p className="truncate text-xs text-muted-foreground">
                      {result.artists.join(", ")}
                    </p>
                    <p className="truncate text-xs text-muted-foreground tabular">
                      {meta
                        .filter((part): part is string => typeof part === "string" && part.length > 0)
                        .join(" · ")}
                    </p>
                  </div>
                  {busy ? (
                    <Spinner />
                  ) : queued ? (
                    <span className="inline-flex shrink-0 items-center gap-1 text-xs font-medium text-muted-foreground">
                      <Check className="size-4" />
                      Queued
                    </span>
                  ) : result.kind === "song" ? (
                    <span className="hidden shrink-0 items-center gap-1 text-xs font-medium text-primary sm:inline-flex">
                      <Download className="size-4" />
                      Download
                    </span>
                  ) : (
                    <span className="hidden shrink-0 items-center gap-1 text-xs font-medium text-primary sm:inline-flex">
                      <Music2 className="size-4" />
                      Preview
                    </span>
                  )}
                </button>
                {badge}
              </div>
            );
          })}
        </div>
      )}

      <Dialog
        open={preview !== null}
        onOpenChange={(next) => {
          if (!next) setPreview(null);
        }}
      >
        <DialogContent className="max-w-xl">
          {preview !== null && (
            <>
              <div className="flex items-start gap-3">
                <Thumbnail src={preview.thumbnailUrl} alt={preview.title} className="size-16" />
                <div className="min-w-0 flex-1">
                  <DialogTitle>{preview.title}</DialogTitle>
                  <DialogDescription>
                    {preview.artists.join(", ")}
                    {preview.year !== null && preview.year !== undefined
                      ? ` · ${preview.year}`
                      : ""}
                    {albumTracks !== null
                      ? ` · ${albumTracks.length} ${albumTracks.length === 1 ? "track" : "tracks"}`
                      : preview.trackCount !== null && preview.trackCount !== undefined
                        ? ` · ${preview.trackCount} ${preview.trackCount === 1 ? "track" : "tracks"}`
                        : ""}
                  </DialogDescription>
                </div>
              </div>
              <div className="mt-4 max-h-[50vh] overflow-auto rounded-[var(--radius-md)] border border-border">
                {previewLoading ? (
                  <div className="grid h-24 place-items-center">
                    <Spinner />
                  </div>
                ) : previewError !== null ? (
                  <div className="p-4">
                    <EmptyState title="Couldn't load tracks" description={previewError} />
                  </div>
                ) : albumTracks !== null && albumTracks.length > 0 ? (
                  <ol className="divide-y divide-border/60">
                    {albumTracks.map((track, index) => (
                      <li
                        key={track.sourceId}
                        data-testid="album-preview-track"
                        className="flex items-center gap-3 px-3 py-2"
                      >
                        <span className="w-5 shrink-0 text-right text-xs text-muted-foreground tabular">
                          {track.trackNumber ?? index + 1}
                        </span>
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-sm font-medium">{track.title}</p>
                          <p className="truncate text-xs text-muted-foreground">
                            {track.artists.join(", ")}
                          </p>
                        </div>
                        <span className="text-xs text-muted-foreground tabular">
                          {track.durationMs === null || track.durationMs === undefined
                            ? ""
                            : formatDuration(track.durationMs)}
                        </span>
                      </li>
                    ))}
                  </ol>
                ) : (
                  <p className="p-4 text-sm text-muted-foreground">No tracks in this album.</p>
                )}
              </div>
              <div className="mt-4 flex justify-end gap-2">
                <Button variant="outline" onClick={() => setPreview(null)}>
                  Cancel
                </Button>
                <Button
                  autoFocus
                  disabled={busyKey === `album:${preview.sourceId}`}
                  onClick={() => void downloadAlbum(preview)}
                >
                  {busyKey === `album:${preview.sourceId}` ? (
                    <Spinner />
                  ) : (
                    <Download className="size-4" />
                  )}
                  Download album
                </Button>
              </div>
            </>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
