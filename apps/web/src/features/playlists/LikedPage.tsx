import { Disc3, Heart, Play, Shuffle, UserRound } from "lucide-react";
import { store, useEntityVersion, useLiked } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../../ui/tabs";
import { VirtualGrid } from "../../ui/virtual-grid";
import { playTrackIds, shuffleTrackIds } from "../library/actions";
import { AlbumCard } from "../library/AlbumCard";
import { ArtistCard } from "../library/ArtistsPage";
import { TrackList } from "../library/TrackList";
import { GuestEmpty, useIsGuest } from "./PageBits";

const LABEL = "Liked tracks";

function LikedTracks() {
  const ids = useLiked("track");
  if (ids.length === 0) {
    return (
      <EmptyState icon={<Heart />} title="No liked tracks" description="Tracks you like appear here." />
    );
  }
  return (
    <>
      <div className="flex gap-2 px-4 pb-4 @2xl:px-7">
        <Button size="lg" onClick={() => playTrackIds(ids, 0, LABEL)}>
          <Play className="fill-current" />
          Play
        </Button>
        <Button size="lg" variant="outline" onClick={() => shuffleTrackIds(ids, LABEL)}>
          <Shuffle />
          Shuffle
        </Button>
      </div>
      <TrackList trackIds={ids} contextLabel={LABEL} testId="liked-tracks" rowTestId="liked-track" />
    </>
  );
}

function LikedAlbums() {
  const ids = useLiked("album");
  useEntityVersion("albums");
  if (ids.length === 0) {
    return (
      <EmptyState icon={<Disc3 />} title="No liked albums" description="Albums you like appear here." />
    );
  }
  return (
    <VirtualGrid
      items={ids}
      getKey={(id) => id}
      captionRem={3.75}
      testId="liked-albums"
      renderItem={(id, width) => {
        const album = store.getAlbum(id);
        return album === undefined ? null : <AlbumCard album={album} sizes={`${width}px`} />;
      }}
    />
  );
}

function LikedArtists() {
  const ids = useLiked("artist");
  useEntityVersion("artists");
  if (ids.length === 0) {
    return (
      <EmptyState
        icon={<UserRound />}
        title="No liked artists"
        description="Artists you like appear here."
      />
    );
  }
  return (
    <VirtualGrid
      items={ids}
      getKey={(id) => id}
      captionRem={3.75}
      compactColumns={3}
      minColumnRem={9.5}
      testId="liked-artists"
      renderItem={(id, width) => {
        const artist = store.getArtist(id);
        return artist === undefined ? null : <ArtistCard artist={artist} sizes={`${width}px`} />;
      }}
    />
  );
}

export function LikedPage() {
  if (useIsGuest()) return <GuestEmpty />;
  return (
    <Page id="liked-page" title="Liked">
      <Tabs defaultValue="tracks">
        <PageHeader title="Liked">
          <TabsList>
            <TabsTab value="tracks">Tracks</TabsTab>
            <TabsTab value="albums">Albums</TabsTab>
            <TabsTab value="artists">Artists</TabsTab>
          </TabsList>
        </PageHeader>
        <TabsPanel value="tracks">
          <LikedTracks />
        </TabsPanel>
        <TabsPanel value="albums">
          <LikedAlbums />
        </TabsPanel>
        <TabsPanel value="artists">
          <LikedArtists />
        </TabsPanel>
      </Tabs>
    </Page>
  );
}
