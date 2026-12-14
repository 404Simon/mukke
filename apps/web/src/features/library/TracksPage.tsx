import { ListEnd, ListPlus, Music2, Play, X } from "lucide-react";
import { useMemo, useState } from "react";
import { store } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { formatCount } from "../playlists/format";
import { playNextIds, playTrackIds, queueIds } from "./actions";
import { useStoreVersion } from "./hooks";
import {
  sortTracks,
  updateSelection,
  type SelectionMods,
  type SelectionState,
  type SortDir,
  type TrackSort,
} from "./logic";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

export function TracksPage() {
  const version = useStoreVersion();
  const [sort, setSort] = useState<TrackSort>("title");
  const [sortDir, setSortDir] = useState<SortDir>("asc");
  const [selection, setSelection] = useState<SelectionState>({
    selected: new Set(),
    anchor: null,
  });

  const sortedIds = useMemo(() => {
    void version;
    const tracks = sortTracks(
      store.snapshot().tracks,
      sort,
      sortDir,
      (artistId) => store.getArtist(artistId)?.name ?? "",
      (albumId) => store.getAlbum(albumId)?.title ?? "",
    );
    return tracks.map((track) => track.id);
  }, [version, sort, sortDir]);

  const selectedIds = useMemo(
    () => sortedIds.filter((id) => selection.selected.has(id)),
    [sortedIds, selection.selected],
  );

  function onSortChange(next: TrackSort) {
    if (next === sort) {
      setSortDir((current) => (current === "asc" ? "desc" : "asc"));
    } else {
      setSort(next);
      setSortDir("asc");
    }
  }

  function onSelectTrack(trackId: string, mods: SelectionMods) {
    setSelection((current) => updateSelection(current, trackId, sortedIds, mods));
  }

  useRegisterCommands(
    () =>
      selectedIds.length === 0
        ? []
        : [
            {
              id: "library.clear-selection",
              title: "Clear track selection",
              section: "Library",
              keywords: ["deselect", "selected", "tracks"],
              icon: X,
              run: () => setSelection({ selected: new Set(), anchor: null }),
            },
          ],
    [selectedIds.length],
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 items-end justify-between gap-3 border-b border-border p-4 sm:p-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Tracks</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            {formatCount(sortedIds.length, "track")}
          </p>
        </div>
      </header>
      {selectedIds.length > 0 && (
        <div
          data-testid="selection-bar"
          className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border bg-muted/40 px-4 py-1.5 text-sm"
        >
          <span className="tabular">{selectedIds.length} selected</span>
          <Button size="sm" onClick={() => playTrackIds(selectedIds, 0, "Selected tracks")}>
            <Play className="size-3.5" />
            Play
          </Button>
          <Button size="sm" variant="outline" onClick={() => playNextIds(selectedIds)}>
            <ListPlus className="size-3.5" />
            Play next
          </Button>
          <Button size="sm" variant="outline" onClick={() => queueIds(selectedIds)}>
            <ListEnd className="size-3.5" />
            Add to queue
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setSelection({ selected: new Set(), anchor: null })}
          >
            <X className="size-3.5" />
            Clear
          </Button>
        </div>
      )}
      {sortedIds.length === 0 ? (
        <div className="p-6">
          <EmptyState
            icon={<Music2 className="size-5" />}
            title="No tracks yet"
            description="Tracks appear here once music has been scanned or downloaded."
          />
        </div>
      ) : (
        <TrackList
          trackIds={sortedIds}
          contextLabel="All tracks"
          variant="table"
          selectedIds={selection.selected}
          onSelectTrack={onSelectTrack}
          sort={sort}
          sortDir={sortDir}
          onSortChange={onSortChange}
          className="min-h-0 flex-1"
          testId="tracks-list"
        />
      )}
    </div>
  );
}
