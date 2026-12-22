import { useRouter } from "@tanstack/react-router";
import { Check, ChevronRight, Download, Link2, Search, X } from "lucide-react";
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
import {
  errorMessage,
  formatDuration,
  looksLikeUrl,
} from "./helpers";
import { cn } from "../../ui/utils";
import { pillClass, pillGroupClass } from "../../ui/tabs";
import { useIngest } from "./store";
import { Thumbnail } from "./Thumbnail";
import type {
  IngestAlbumTrack,
  IngestKind,
  IngestSearchResult,
} from "./types";

function InLibraryLink({ result }: { result: IngestSearchResult }) {
  const router = useRouter();
  const trackId = result.inLibrary?.trackId ?? "";
  const track = useTrack(trackId);
  if (result.inLibrary === null || result.inLibrary === undefined) return null;
  const albumId = result.inLibrary.albumId ?? track?.albumId ?? null;
  const className =
    "absolute top-2.5 right-15 z-10 rounded-full bg-foreground/10 px-2.5 py-0.5 text-xs font-semibold";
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

export function SearchPanel({ playlistId }: { playlistId: string | null }) {
  const createJob = useIngest((state) => state.createJob);
  const searchRequest = useIngest((state) => state.searchRequest);
  const [kind, setKind] = useState<IngestKind>("song");
  const [query, setQuery] = useState("");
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
  const isUrl = looksLikeUrl(trimmedQuery);

  useEffect(() => {
    if (!useIngest.getState().loaded && !useIngest.getState().loading) {
      void useIngest.getState().loadJobs(true);
    }
  }, []);

  useEffect(() => {
    if (searchRequest.nonce === 0) return;
    if (searchRequest.kind !== undefined) setKind(searchRequest.kind);
    if (searchRequest.query !== undefined) setQuery(searchRequest.query);
    const frame = requestAnimationFrame(() => {
      document.getElementById("ingest-search-input")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [searchRequest]);

  useEffect(() => {
    if (isUrl || trimmedQuery.length === 0) {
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
  }, [trimmedQuery, kind, isUrl]);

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

  function submit(event: FormEvent) {
    event.preventDefault();
    if (isUrl) {
      void startDownload({ type: "url", url: trimmedQuery }, "import", () => setQuery(""));
      return;
    }
    const first = results[0];
    if (first !== undefined && searchedFor === trimmedQuery) void startSearchResult(first);
  }

  async function downloadAlbum(result: IngestSearchResult) {
    await startDownload(
      { type: "ytmusic", kind: "album", sourceId: result.sourceId },
      `album:${result.sourceId}`,
      () => setPreview(null),
    );
  }

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <form onSubmit={submit} className="relative">
        <Search className="pointer-events-none absolute top-1/2 left-4 size-5 -translate-y-1/2 text-muted-foreground" />
        <Input
          id="ingest-search-input"
          type="text"
          inputMode="search"
          enterKeyHint={isUrl ? "go" : "search"}
          autoCapitalize="none"
          autoComplete="off"
          autoCorrect="off"
          aria-label={isUrl ? "Import URL" : "Search YouTube Music"}
          placeholder="Song, album or link"
          className="h-13 pr-13 pl-12 text-lg"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        {query.length > 0 && (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Clear search"
            className="absolute! top-1/2 right-1.5 -translate-y-1/2"
            onClick={() => {
              setQuery("");
              document.getElementById("ingest-search-input")?.focus();
            }}
          >
            <X />
          </Button>
        )}
      </form>
      {isUrl ? (
        <Button
          size="lg"
          className="self-start"
          disabled={busyKey === "import"}
          onClick={submit}
        >
          {busyKey === "import" ? <Spinner /> : <Link2 />}
          Import this link
        </Button>
      ) : (
        <div role="group" aria-label="Search kind" className={pillGroupClass}>
          {(["song", "album"] as const).map((option) => (
            <button
              key={option}
              type="button"
              className={pillClass}
              aria-pressed={kind === option}
              onClick={() => setKind(option)}
            >
              {option === "song" ? "Songs" : "Albums"}
            </button>
          ))}
        </div>
      )}

      {!isUrl && trimmedQuery.length > 0 && (
        <div className="-mx-2 flex flex-col">
          {searching && results.length === 0 && (
            <div className="flex items-center gap-2 px-2 py-2 text-muted-foreground">
              <Spinner />
              Searching…
            </div>
          )}
          {error !== null && (
            <p role="alert" className="px-2 py-2 text-danger">
              {error}
            </p>
          )}
          {!searching && error === null && searchedFor === trimmedQuery && results.length === 0 && (
            <p className="px-2 py-2 text-muted-foreground">No results for “{trimmedQuery}”.</p>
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
                className="relative flex items-center rounded-md hover:bg-foreground/7"
              >
                {badge}
                <button
                  type="button"
                  aria-label={
                    result.kind === "song"
                      ? `Download ${result.title}`
                      : `Preview ${result.title}`
                  }
                  disabled={busy || queued}
                  className="group flex min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-md p-2 text-left disabled:cursor-default"
                  onClick={() => void startSearchResult(result)}
                >
                  <Thumbnail
                    src={result.thumbnailUrl}
                    alt={result.title}
                    className="size-14"
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-semibold">{result.title}</p>
                    <p className="truncate text-sm text-muted-foreground">
                      {result.artists.join(", ")}
                    </p>
                    <p className="truncate text-sm text-muted-foreground tabular">
                      {meta
                        .filter((part): part is string => typeof part === "string" && part.length > 0)
                        .join(" · ")}
                    </p>
                  </div>
                  <span
                    className={cn(
                      "grid size-10 shrink-0 place-items-center rounded-full bg-foreground/10 text-tint group-enabled:group-hover:bg-primary group-enabled:group-hover:text-primary-foreground [&_svg]:size-5",
                      queued && "bg-transparent text-success",
                    )}
                  >
                    {busy ? (
                      <Spinner />
                    ) : queued ? (
                      <Check aria-label="Queued" />
                    ) : result.kind === "song" ? (
                      <Download />
                    ) : (
                      <ChevronRight />
                    )}
                  </span>
                </button>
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
                <Thumbnail src={preview.thumbnailUrl} alt={preview.title} className="size-20 rounded-md" />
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
              <div className="mt-4 max-h-[50dvh] overflow-auto">
                {previewLoading ? (
                  <div className="grid h-24 place-items-center">
                    <Spinner />
                  </div>
                ) : previewError !== null ? (
                  <div className="p-4">
                    <EmptyState title="Couldn't load tracks" description={previewError} />
                  </div>
                ) : albumTracks !== null && albumTracks.length > 0 ? (
                  <ol>
                    {albumTracks.map((track, index) => (
                      <li
                        key={track.sourceId}
                        data-testid="album-preview-track"
                        className="flex items-center gap-3 py-2"
                      >
                        <span className="w-5 shrink-0 text-right text-xs text-muted-foreground tabular">
                          {track.trackNumber ?? index + 1}
                        </span>
                        <div className="min-w-0 flex-1">
                          <p className="truncate font-medium">{track.title}</p>
                          <p className="truncate text-sm text-muted-foreground">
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
