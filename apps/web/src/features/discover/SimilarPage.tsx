import { AudioLines, Music2 } from "lucide-react";
import { useMemo } from "react";
import { api, unwrap } from "../../api/client";
import { useTrack } from "../../data/store";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { Spinner } from "../../ui/spinner";
import { SectionTitle } from "../library/Shelf";
import { useSimilarTracks } from "../library/similar";
import { TrackList } from "../library/TrackList";
import { ArtistNames } from "../playlists/Artists";
import { useIsGuest } from "../playlists/PageBits";
import { FindMoreButton, SuggestionList, useSuggestions, type SuggestionSource } from "./suggestions";

function closeTo(trackId: string): SuggestionSource {
  const params = { params: { path: { id: trackId } } };
  const fetch = () => unwrap(api.GET("/api/v1/tracks/{id}/suggestions", params));
  const refresh = () => unwrap(api.POST("/api/v1/tracks/{id}/suggestions/refresh", params));
  return {
    refresh,
    fetch: async () => {
      const found = await fetch();
      if (found.working || typeof found.refreshedAt === "number") return found;
      await refresh();
      return fetch();
    },
  };
}

function LibrarySongs({ trackId, title }: { trackId: string; title: string }) {
  const similar = useSimilarTracks(trackId);
  if (similar === null) {
    return (
      <div className="grid place-items-center py-16">
        <Spinner />
      </div>
    );
  }
  if (similar.length === 0) {
    return (
      <EmptyState
        icon={<AudioLines />}
        title="Nothing close enough"
        description="No song in your library really sounds like this one."
      />
    );
  }
  return (
    <TrackList
      trackIds={similar}
      contextLabel={`Similar to ${title}`}
      testId="similar-tracks"
      rowTestId="similar-track"
    />
  );
}

function NewSongs({ trackId }: { trackId: string }) {
  const source = useMemo(() => closeTo(trackId), [trackId]);
  const state = useSuggestions(source);
  return (
    <section data-testid="new-songs" className="flex flex-col gap-2">
      <SectionTitle title="New songs">
        <FindMoreButton state={state} />
      </SectionTitle>
      <div>
        <SuggestionList
          state={state}
          seedId={trackId}
          emptyHint="No new song really sounds like this one."
        />
      </div>
    </section>
  );
}

export function SimilarPage({ trackId }: { trackId: string }) {
  const track = useTrack(trackId);
  const guest = useIsGuest();
  if (track === undefined) {
    return (
      <Page id="similar-page">
        <EmptyState
          className="min-h-dvh"
          icon={<Music2 />}
          title="Song not found"
          description="It may have been removed from the library."
        />
      </Page>
    );
  }
  const title = `Like ${track.title}`;
  return (
    <Page id="similar-page" title={title}>
      <PageHeader title={title} meta={<ArtistNames ids={track.artistIds} />} />
      <div className="flex flex-col gap-9">
        <section className="flex flex-col gap-2">
          <SectionTitle title="In your library" />
          <LibrarySongs trackId={trackId} title={track.title} />
        </section>
        {!guest && <NewSongs trackId={trackId} />}
      </div>
    </Page>
  );
}
