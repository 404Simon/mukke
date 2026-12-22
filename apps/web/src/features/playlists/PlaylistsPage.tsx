import { ListMusic, Plus } from "lucide-react";
import { memo } from "react";
import type { Playlist } from "../../api/types";
import { store, usePlaylistSummary, usePlaylists } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { VirtualGrid } from "../../ui/virtual-grid";
import { MediaCard } from "../library/AlbumCard";
import { formatCount, formatLongDuration } from "./format";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { useNewPlaylist } from "./playlist-dialogs";
import { PlaylistCover } from "./PlaylistCover";

export const PlaylistCard = memo(function PlaylistCard({ playlist }: { playlist: Playlist }) {
  const summary = usePlaylistSummary(playlist.id);
  return (
    <MediaCard
      to="/playlists/$id"
      id={playlist.id}
      testId="playlist-card"
      title={playlist.name}
      subtitle={`${formatCount(summary.count, "track")} · ${formatLongDuration(summary.durationMs)}`}
      cover={
        <PlaylistCover
          playlistId={playlist.id}
          name={playlist.name}
          sizes="(min-width: 672px) 200px, 45vw"
          className="aspect-square w-full rounded-md"
        />
      }
      trackIds={() => store.getPlaylistItems(playlist.id).map((item) => item.trackId)}
    />
  );
});

export function PlaylistsPage() {
  const guest = useIsGuest();
  const playlists = usePlaylists();
  const newPlaylist = useNewPlaylist();
  if (guest) return <GuestEmpty />;
  return (
    <Page id="playlists-page" title="Playlists">
      <PageHeader title="Playlists" meta={formatCount(playlists.length, "playlist")}>
        <Button onClick={newPlaylist}>
          <Plus />
          New playlist
        </Button>
      </PageHeader>
      {playlists.length === 0 ? (
        <EmptyState
          icon={<ListMusic />}
          title="No playlists yet"
          description="Create a playlist and start adding tracks."
        />
      ) : (
        <VirtualGrid
          items={playlists}
          getKey={(playlist) => playlist.id}
          captionRem={3.75}
          testId="playlists-grid"
          renderItem={(playlist) => <PlaylistCard playlist={playlist} />}
        />
      )}
    </Page>
  );
}
