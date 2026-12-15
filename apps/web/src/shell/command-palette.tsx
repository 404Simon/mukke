import { useVirtualizer } from "@tanstack/react-virtual";
import { useRouter } from "@tanstack/react-router";
import {
  Album as AlbumIcon,
  Command as CommandIcon,
  ListMusic,
  Music2,
  Search,
  User as UserIcon,
  X,
} from "lucide-react";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";
import { foldText, search } from "../data/search";
import { store } from "../data/store";
import { Command, CommandInput } from "../ui/command";
import { Dialog, DialogContent, DialogTitle } from "../ui/dialog";
import { Kbd } from "../ui/kbd";
import { cn } from "../ui/utils";
import { afterOverlayClose, cssPx, useMediaQuery } from "./media";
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

const HEADER_HEIGHT = 28;
const ITEM_HEIGHT = cssPx("--row-h", 48) - 16;

function includesTokens(haystack: string, tokens: string[]): boolean {
  if (tokens.length === 0) return true;
  const folded = foldText(haystack);
  return tokens.every((token) => folded.includes(token));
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
  const showHints = useMediaQuery("(hover: hover) and (pointer: fine)");

  const rows = useMemo(() => {
    void storeVersion;
    const tokens = foldText(query).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
    const result: PaletteRow[] = [];
    const navigate = (path: string) => {
      closePalette();
      afterOverlayClose(() => router.history.push(path));
    };

    const hits = query.trim().length === 0 ? [] : search(query, 20);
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
            icon: <Music2 className="size-(--icon)" />,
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
            subtitle: artist?.name,
            icon: <AlbumIcon className="size-(--icon)" />,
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
            icon: <UserIcon className="size-(--icon)" />,
            run: () => navigate(`/artists/${artist.id}`),
          });
        }
      }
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
          icon: <ListMusic className="size-(--icon)" />,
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
          icon: Icon === undefined ? <CommandIcon className="size-(--icon)" /> : <Icon className="size-(--icon)" />,
          shortcut: command.shortcut,
          run: () => {
            closePalette();
            afterOverlayClose(() => void command.run());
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
        icon: <Icon className="size-(--icon)" />,
        run: () => {
          closePalette();
          afterOverlayClose(() => void command.run(trimmed));
        },
      });
    }
    return result;
  }, [query, commands, storeVersion, closePalette, router]);

  useEffect(() => {
    const first = rows.findIndex((row) => row.type === "item");
    setActiveIndex(first);
  }, [query, rows.length]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "header" ? HEADER_HEIGHT : ITEM_HEIGHT),
    overscan: 8,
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
        className="max-w-xl overflow-hidden p-0"
        aria-label="Command palette"
        onKeyDown={handleKeyDown}
      >
        <DialogTitle className="sr-only">Command palette</DialogTitle>
        <Command className="rounded-none border-0 shadow-none">
          <div className="relative">
            <CommandInput
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Search library, playlists and commands"
              aria-label="Search library, playlists and commands"
              aria-controls="command-palette-list"
              autoFocus
              className="pr-12"
            />
            <button
              type="button"
              aria-label="Close"
              onClick={closePalette}
              className="absolute right-1 top-1/2 inline-flex size-(--control-h) min-h-(--control-h) min-w-(--control-h) -translate-y-1/2 cursor-pointer items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']"
            >
              <X className="size-(--icon)" />
            </button>
          </div>
          <div
            id="command-palette-list"
            ref={parentRef}
            data-slot="command-list"
            role="listbox"
            className="relative h-[min(340px,55dvh)] overflow-y-auto p-1"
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
                        className="absolute left-0 top-0 flex w-full items-end px-2 pb-1 text-xs font-medium text-muted-foreground"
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
                      className={cn(
                        "absolute left-0 top-0 flex min-h-(--control-h) w-full cursor-pointer items-center gap-2 rounded-[var(--radius-sm)] px-2 text-left text-sm outline-none hover:bg-accent data-[selected]:bg-accent data-[selected]:text-accent-foreground after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']",
                      )}
                      style={{
                        height: virtualRow.size,
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                      onPointerMove={(event) => {
                        if (event.pointerType === "mouse") setActiveIndex(virtualRow.index);
                      }}
                      onClick={row.run}
                    >
                      <span className="shrink-0 text-muted-foreground">{row.icon}</span>
                      <span className="min-w-0 flex-1 truncate">{row.title}</span>
                      {row.subtitle !== undefined && row.subtitle.length > 0 && (
                        <span className="hidden min-w-0 max-w-1/2 shrink truncate text-xs text-muted-foreground sm:block">
                          {row.subtitle}
                        </span>
                      )}
                      {row.shortcut !== undefined && <Kbd>{row.shortcut}</Kbd>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
          {showHints && (
          <div className="flex items-center justify-between border-t border-border px-3 py-2 text-xs text-muted-foreground">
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
