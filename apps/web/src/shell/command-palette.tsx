import { useVirtualizer } from "@tanstack/react-virtual";
import { useRouter } from "@tanstack/react-router";
import {
  Command as CommandIcon,
  Search,
} from "lucide-react";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ComponentType,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";
import { search } from "../data/search";
import { foldText } from "../data/text";
import { store } from "../data/store";
import { Cover } from "../features/playlists/Cover";
import { Command, CommandInput } from "../ui/command";
import { Dialog, DialogContent, DialogTitle } from "../ui/dialog";
import { Kbd } from "../ui/kbd";
import { cn } from "../ui/utils";
import { useMediaQuery, useRowHeight } from "./media";
import { isTypingTarget, useRegistry } from "./registry";
import { useShellUi } from "./ui-state";

type PaletteRow =
  | { type: "header"; key: string; label: string }
  | {
      type: "item";
      key: string;
      title: string;
      subtitle?: string;
      icon: ReactNode;
      shortcut?: string;
      run: () => void;
    };

const HEADER_HEIGHT = 36;
const LIBRARY_HITS = 12;

function includesTokens(haystack: string, tokens: string[]): boolean {
  if (tokens.length === 0) return true;
  const folded = foldText(haystack);
  return tokens.every((token) => folded.includes(token));
}

function PaletteIcon({ icon: Icon }: { icon: ComponentType<{ className?: string }> }) {
  return (
    <span className="grid size-10 place-items-center rounded-sm bg-foreground/8">
      <Icon className="size-(--icon)" />
    </span>
  );
}

function PaletteCover({
  artworkId,
  title,
  round = false,
}: {
  artworkId?: string | null;
  title: string;
  round?: boolean;
}) {
  return <Cover artworkId={artworkId} alt={title} className={cn("size-10", round && "rounded-full")} />;
}

export default function CommandPalette() {
  const router = useRouter();
  const closePalette = useShellUi((state) => state.closePalette);
  const commands = useRegistry((state) => state.commands);
  const storeVersion = useSyncExternalStore(
    store.subscribe,
    () => store.version,
    () => store.version,
  );
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(-1);
  const parentRef = useRef<HTMLDivElement | null>(null);
  const rowHeight = useRowHeight();
  const showHints = useMediaQuery("(hover: hover) and (pointer: fine)");

  const rows = useMemo(() => {
    void storeVersion;
    const tokens = foldText(query).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
    const result: PaletteRow[] = [];
    const navigate = (path: string) => {
      closePalette();
      router.history.push(path);
    };

    const hits = query.trim().length === 0 ? [] : search(query, LIBRARY_HITS);
    if (hits.length > 0) {
      result.push({ type: "header", key: "header-library", label: "Library" });
      for (const hit of hits) {
        if (hit.kind === "track") {
          const track = store.getTrack(hit.id);
          if (track === undefined) continue;
          const artists = track.artistIds
            .map((id) => store.getArtist(id)?.name)
            .filter((name): name is string => name !== undefined);
          const album = store.getAlbum(track.albumId);
          result.push({
            type: "item",
            key: `track:${track.id}`,
            title: track.title,
            subtitle: [artists.join(", "), album?.title].filter(Boolean).join(" · "),
            icon: <PaletteCover artworkId={track.artworkId} title={track.title} />,
            run: () => navigate(`/albums/${track.albumId}`),
          });
        } else if (hit.kind === "album") {
          const album = store.getAlbum(hit.id);
          if (album === undefined) continue;
          const artist = store.getArtist(album.artistId);
          result.push({
            type: "item",
            key: `album:${album.id}`,
            title: album.title,
            subtitle: `Album by ${artist?.name ?? "Unknown artist"}`,
            icon: <PaletteCover artworkId={album.artworkId} title={album.title} />,
            run: () => navigate(`/albums/${album.id}`),
          });
        } else {
          const artist = store.getArtist(hit.id);
          if (artist === undefined) continue;
          result.push({
            type: "item",
            key: `artist:${artist.id}`,
            title: artist.name,
            subtitle: "Artist",
            icon: <PaletteCover title={artist.name} round />,
            run: () => navigate(`/artists/${artist.id}`),
          });
        }
      }
      result.push({
        type: "item",
        key: "library:all",
        title: "Show all results",
        icon: <PaletteIcon icon={Search} />,
        run: () => navigate(`/search?q=${encodeURIComponent(query.trim())}`),
      });
    }

    const playlists = store
      .getPlaylists()
      .filter((playlist) => includesTokens(playlist.name, tokens))
      .slice(0, 12);
    if (playlists.length > 0) {
      result.push({ type: "header", key: "header-playlists", label: "Playlists" });
      for (const playlist of playlists) {
        result.push({
          type: "item",
          key: `playlist:${playlist.id}`,
          title: playlist.name,
          subtitle: playlist.description.length > 0 ? playlist.description : "Playlist",
          icon: (
            <PaletteCover artworkId={store.playlistSummary(playlist.id).artworkIds[0]} title={playlist.name} />
          ),
          run: () => navigate(`/playlists/${playlist.id}`),
        });
      }
    }

    const matchedCommands = commands.filter((command) =>
      command.withQuery !== true &&
      includesTokens(
        [command.title, command.section ?? "", ...(command.keywords ?? [])].join(" "),
        tokens,
      ),
    );
    if (matchedCommands.length > 0) {
      result.push({ type: "header", key: "header-commands", label: "Commands" });
      for (const command of matchedCommands) {
        const Icon = command.icon;
        result.push({
          type: "item",
          key: `command:${command.id}`,
          title: command.title,
          subtitle: command.section,
          icon: <PaletteIcon icon={Icon ?? CommandIcon} />,
          shortcut: command.shortcut,
          run: () => {
            closePalette();
            void command.run();
          },
        });
      }
    }
    const trimmed = query.trim();
    const queryCommands =
      trimmed.length === 0 ? [] : commands.filter((command) => command.withQuery === true);
    for (const command of queryCommands) {
      const label = command.section ?? "Actions";
      if (!result.some((row) => row.type === "header" && row.label === label)) {
        result.push({ type: "header", key: `header-query-${label}`, label });
      }
      const Icon = command.icon ?? CommandIcon;
      result.push({
        type: "item",
        key: `query:${command.id}`,
        title: `${command.title} “${trimmed}”`,
        icon: <PaletteIcon icon={Icon} />,
        run: () => {
          closePalette();
          void command.run(trimmed);
        },
      });
    }
    return result;
  }, [query, commands, storeVersion, closePalette, router]);

  const firstItem = rows.findIndex((row) => row.type === "item");
  useEffect(() => {
    setActiveIndex(firstItem);
  }, [query, rows.length, firstItem]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "header" ? HEADER_HEIGHT : rowHeight),
    overscan: 12,
    useFlushSync: false,
  });

  function moveActive(delta: number) {
    if (rows.length === 0) return;
    let next = activeIndex;
    for (let step = 0; step < rows.length; step += 1) {
      next = (next + delta + rows.length) % rows.length;
      if (rows[next]?.type === "item") {
        setActiveIndex(next);
        virtualizer.scrollToIndex(next, { align: "auto" });
        return;
      }
    }
  }

  function runActive() {
    const row = rows[activeIndex];
    if (row?.type === "item") row.run();
  }

  function handleKeyDown(event: ReactKeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveActive(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveActive(-1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      runActive();
    } else if (
      (event.key === "j" || event.key === "k") &&
      !isTypingTarget(event.target) &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey
    ) {
      event.preventDefault();
      moveActive(event.key === "j" ? 1 : -1);
    }
  }

  return (
    <Dialog open onOpenChange={(open) => { if (!open) closePalette(); }}>
      <DialogContent
        className="overflow-hidden p-0 pb-0 max-sm:h-[90dvh] sm:max-w-2xl sm:self-start sm:pb-0 sm:mt-[10dvh]"
        aria-label="Command palette"
        onKeyDown={handleKeyDown}
      >
        <DialogTitle className="sr-only">Command palette</DialogTitle>
        <Command>
          <CommandInput
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search music, playlists and commands"
            aria-label="Search library, playlists and commands"
            aria-controls="command-palette-list"
            autoFocus
          />
          <div
            id="command-palette-list"
            ref={parentRef}
            data-slot="command-list"
            role="listbox"
            className="relative h-[min(30rem,60dvh)] overflow-y-auto overscroll-contain p-2 max-sm:h-[calc(90dvh-5.5rem)]"
          >
            {rows.length === 0 ? (
              <div className="flex h-full items-center justify-center gap-2 text-sm text-muted-foreground">
                <Search className="size-(--icon)" />
                No results for “{query}”
              </div>
            ) : (
              <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                {virtualizer.getVirtualItems().map((virtualRow) => {
                  const row = rows[virtualRow.index];
                  if (row === undefined) return null;
                  if (row.type === "header") {
                    return (
                      <div
                        key={row.key}
                        className="absolute left-0 top-0 flex w-full items-end px-2.5 pb-1.5 text-sm font-semibold text-muted-foreground"
                        style={{
                          height: virtualRow.size,
                          transform: `translateY(${virtualRow.start}px)`,
                        }}
                      >
                        {row.label}
                      </div>
                    );
                  }
                  const selected = virtualRow.index === activeIndex;
                  return (
                    <button
                      key={row.key}
                      type="button"
                      role="option"
                      aria-selected={selected}
                      data-selected={selected ? "" : undefined}
                      className="absolute top-0 left-0 flex w-full cursor-pointer items-center gap-3 rounded-md px-2.5 text-left outline-none data-[selected]:bg-foreground/10"
                      style={{
                        height: virtualRow.size,
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                      onPointerMove={(event) => {
                        if (event.pointerType === "mouse") setActiveIndex(virtualRow.index);
                      }}
                      onClick={row.run}
                    >
                      {row.icon}
                      <span className="min-w-0 flex-1">
                        <span className="block truncate font-medium">{row.title}</span>
                        {row.subtitle !== undefined && row.subtitle.length > 0 && (
                          <span className="block truncate text-sm text-muted-foreground">
                            {row.subtitle}
                          </span>
                        )}
                      </span>
                      {row.shortcut !== undefined && <Kbd>{row.shortcut}</Kbd>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
          {showHints && (
          <div className="flex items-center justify-between border-t border-foreground/10 px-4 py-2.5 text-xs text-muted-foreground">
            <span className="flex items-center gap-1.5">
              <Kbd>↑</Kbd>
              <Kbd>↓</Kbd>
              navigate
            </span>
            <span className="flex items-center gap-1.5">
              <Kbd>Enter</Kbd>
              run
            </span>
            <span className="flex items-center gap-1.5">
              <Kbd>Esc</Kbd>
              close
            </span>
          </div>
          )}
        </Command>
      </DialogContent>
    </Dialog>
  );
}
