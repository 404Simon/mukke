import { Music2, Play, Shuffle, X } from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import type { SortDir, TrackSort } from "../../data/sort";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { formatCount } from "../playlists/format";
import { playNextIds, playTrackIds, queueIds, shuffleTrackIds } from "./actions";
import { useSortedTracks } from "./hooks";
import { updateSelection, type SelectionMods, type SelectionState } from "./logic";
import { SelectionBar } from "./SelectionBar";
import { SortSelect } from "./SortSelect";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

const SORTS: readonly { value: TrackSort; label: string }[] = [
  { value: "title", label: "Title" },
  { value: "artist", label: "Artist" },
  { value: "album", label: "Album" },
  { value: "added", label: "Date added" },
  { value: "duration", label: "Duration" },
];

const NO_SELECTION: SelectionState = { selected: new Set(), anchor: null };

export function TracksPage() {
  const [sort, setSort] = useState<TrackSort>("title");
  const [sortDir, setSortDir] = useState<SortDir>("asc");
  const [selection, setSelection] = useState<SelectionState>(NO_SELECTION);
  const clearSelection = useCallback(() => setSelection(NO_SELECTION), []);

  const sortedTracks = useSortedTracks(sort, sortDir);
  const sortedIds = useMemo(() => sortedTracks.map((track) => track.id), [sortedTracks]);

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

  const onSelectTrack = useCallback(
    (trackId: string, mods: SelectionMods) => {
      setSelection((current) => updateSelection(current, trackId, sortedIds, mods));
    },
    [sortedIds],
  );

  const pageCommands = useMemo(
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
              run: clearSelection,
            },
          ],
    [selectedIds.length, clearSelection],
  );
  useRegisterCommands(pageCommands);

  return (
    <Page id="tracks-page" title="Tracks">
      <PageHeader title="Tracks" meta={formatCount(sortedIds.length, "track")}>
        <Button
          disabled={sortedIds.length === 0}
          onClick={() => shuffleTrackIds(sortedIds, "All tracks")}
        >
          <Shuffle />
          Shuffle all
        </Button>
        <SortSelect
          value={sort}
          options={SORTS}
          onChange={setSort}
          label="Sort tracks"
          className="@2xl:hidden"
        />
      </PageHeader>
      {sortedIds.length === 0 ? (
        <EmptyState
          icon={<Music2 />}
          title="No tracks yet"
          description="Tracks appear here once music has been scanned or downloaded."
        />
      ) : (
        <TrackList
          trackIds={sortedIds}
          contextLabel="All tracks"
          selectedIds={selection.selected}
          onSelectTrack={onSelectTrack}
          sort={sort}
          sortDir={sortDir}
          onSortChange={onSortChange}
          testId="tracks-list"
        />
      )}
      {selectedIds.length > 0 && (
        <SelectionBar count={selectedIds.length} onClear={clearSelection}>
          <Button size="sm" onClick={() => playTrackIds(selectedIds, 0, "Selected tracks")}>
            <Play className="fill-current" />
            Play
          </Button>
          <Button size="sm" variant="ghost" onClick={() => playNextIds(selectedIds)}>
            Play next
          </Button>
          <Button size="sm" variant="ghost" onClick={() => queueIds(selectedIds)}>
            Queue
          </Button>
        </SelectionBar>
      )}
    </Page>
  );
}
