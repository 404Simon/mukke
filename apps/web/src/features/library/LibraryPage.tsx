import { ChevronRight, Plus } from "lucide-react";
import { useSession } from "../../data/session";
import { useLibraryCounts, useLiked, usePlaylists } from "../../data/store";
import type { NavItem } from "../../shell/registry";
import { useNavItems, useNavLink } from "../../shell/use-nav";
import { Button } from "../../ui/button";
import { Page, PageHeader } from "../../ui/page";
import { PlaylistCard } from "../playlists/PlaylistsPage";
import { useNewPlaylist } from "../playlists/playlist-dialogs";
import { SectionTitle } from "./Shelf";

function LibraryLink({ item, count }: { item: NavItem; count: number | undefined }) {
  const Icon = item.icon;
  return (
    <a
      {...useNavLink(item.to)}
      className="flex h-14 items-center gap-4 rounded-md px-2 hover:bg-hover active:bg-foreground/10"
    >
      <Icon className="size-6 text-tint" />
      <span className="flex-1 text-lg font-semibold">{item.label}</span>
      <span className="text-sm text-muted-foreground tabular">{count}</span>
      <ChevronRight className="size-5 text-muted-foreground" />
    </a>
  );
}

export function LibraryPage() {
  const guest = useSession((state) => state.user?.role === "guest");
  const items = useNavItems("library");
  const counts = useLibraryCounts();
  const liked = useLiked("track").length;
  const playlists = usePlaylists();
  const newPlaylist = useNewPlaylist();
  const countOf: Record<string, number> = { ...counts, liked };
  return (
    <Page id="library-page" title="Library">
      <PageHeader title="Library" />
      <div className="px-2 @2xl:px-5">
        {items.map((item) => (
          <LibraryLink key={item.id} item={item} count={countOf[item.id]} />
        ))}
      </div>
      {!guest && (
        <section className="mt-6 flex flex-col gap-3">
          <SectionTitle title="Your playlists">
            <Button variant="outline" size="icon" aria-label="New playlist" onClick={newPlaylist}>
              <Plus />
            </Button>
          </SectionTitle>
          <div className="grid grid-cols-2 gap-x-3.5 gap-y-5 px-4 @2xl:grid-cols-4 @2xl:px-7">
            {playlists.map((playlist) => (
              <PlaylistCard key={playlist.id} playlist={playlist} />
            ))}
          </div>
        </section>
      )}
    </Page>
  );
}
