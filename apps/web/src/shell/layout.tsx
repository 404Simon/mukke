import { useRouter, useRouterState } from "@tanstack/react-router";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Home,
  LogOut,
  Menu as MenuIcon,
  Monitor,
  Moon,
  Music2,
  PanelLeft,
  PanelRight,
  Search,
  Sun,
  User as UserIcon,
  X,
} from "lucide-react";
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { logout, useSession } from "../data/session";
import { useSyncStatus } from "../data/sync";
import { takeOverDevice, useDeviceLock } from "../data/ws";
import { Button } from "../ui/button";
import { Kbd } from "../ui/kbd";
import { Menu, MenuContent, MenuItem, MenuLabel, MenuSeparator, MenuTrigger } from "../ui/menu";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "../ui/sheet";
import { Spinner } from "../ui/spinner";
import { loadExtensions } from "./extension";
import { dispatchKeyBinding, useRegistry } from "./registry";
import { ShortcutHelp } from "./shortcut-help";
import { useTheme, type ThemeMode } from "./theme";
import { useShellUi } from "./ui-state";

loadExtensions();

const CommandPalette = lazy(() => import("./command-palette"));

const SIDEBAR_KEY = "mukke-sidebar-width";
const SIDEBAR_MIN = 180;
const SIDEBAR_MAX = 420;
const SIDEBAR_DEFAULT = 256;

function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() =>
    typeof matchMedia === "undefined" ? false : matchMedia(query).matches,
  );
  useEffect(() => {
    if (typeof matchMedia === "undefined") return;
    const media = matchMedia(query);
    const update = () => setMatches(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return matches;
}

function storedSidebarWidth(): number {
  try {
    const raw = Number(localStorage.getItem(SIDEBAR_KEY));
    if (Number.isFinite(raw) && raw >= SIDEBAR_MIN && raw <= SIDEBAR_MAX) return raw;
  } catch {
    // Storage may be unavailable.
  }
  return SIDEBAR_DEFAULT;
}

const THEME_OPTIONS: { mode: ThemeMode; label: string }[] = [
  { mode: "system", label: "System" },
  { mode: "light", label: "Light" },
  { mode: "dark", label: "Dark" },
];

function ThemeIcon({ mode }: { mode: ThemeMode }) {
  if (mode === "light") return <Sun className="size-4" />;
  if (mode === "dark") return <Moon className="size-4" />;
  return <Monitor className="size-4" />;
}

function ThemeMenu() {
  const mode = useTheme((state) => state.mode);
  const setMode = useTheme((state) => state.setMode);
  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon"
            aria-label="Theme"
            title="Theme"
          />
        }
      >
        <ThemeIcon mode={mode} />
      </MenuTrigger>
      <MenuContent align="end">
        <MenuLabel>Theme</MenuLabel>
        {THEME_OPTIONS.map((option) => (
          <MenuItem key={option.mode} onClick={() => setMode(option.mode)}>
            <ThemeIcon mode={option.mode} />
            <span className="flex-1">{option.label}</span>
            {mode === option.mode && <Check className="size-4" />}
          </MenuItem>
        ))}
      </MenuContent>
    </Menu>
  );
}

function AccountMenu() {
  const user = useSession((state) => state.user);
  return (
    <Menu>
      <MenuTrigger
        render={
          <Button
            variant="ghost"
            size="sm"
            aria-label="Account menu"
            title="Account"
            data-testid="account-menu-trigger"
          />
        }
      >
        <UserIcon className="size-4" />
        <span className="hidden max-w-28 truncate sm:inline">{user?.username ?? "Account"}</span>
      </MenuTrigger>
      <MenuContent align="end">
        <MenuLabel>
          {user?.username ?? "Account"}
          {user !== null && (
            <span className="ml-1 text-xs font-normal text-muted-foreground">({user.role})</span>
          )}
        </MenuLabel>
        <MenuSeparator />
        <MenuItem onClick={() => void logout()}>
          <LogOut className="size-4" />
          Log out
        </MenuItem>
      </MenuContent>
    </Menu>
  );
}

function useNavItems() {
  const extensionNav = useRegistry((state) => state.nav);
  return useMemo(() => {
    const home = { id: "home", label: "Home", to: "/", icon: Home, order: -1000 };
    return [home, ...extensionNav].sort(
      (a, b) => (a.order ?? 0) - (b.order ?? 0) || a.label.localeCompare(b.label),
    );
  }, [extensionNav]);
}

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const navItems = useNavItems();
  const sidebarSlots = useRegistry((state) => state.sidebar);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex h-[var(--topbar-height)] shrink-0 items-center gap-2 px-[var(--sidebar-content-inset)]">
        <span className="grid size-7 place-items-center rounded-[var(--control-radius)] bg-primary text-primary-foreground">
          <Music2 className="size-4" />
        </span>
        <span className="text-base font-semibold tracking-tight">mukke</span>
      </div>
      <nav className="flex flex-col gap-0.5 px-2" aria-label="Main navigation">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active =
            item.to === "/"
              ? pathname === "/"
              : pathname === item.to || pathname.startsWith(`${item.to}/`);
          return (
            <a
              key={item.id}
              href={item.to}
              aria-current={active ? "page" : undefined}
              data-nav-id={item.id}
              className="flex h-8 items-center gap-2.5 rounded-[var(--control-radius)] px-2.5 text-sm font-medium text-sidebar-foreground/80 transition-colors hover:bg-accent hover:text-accent-foreground data-[active]:bg-accent data-[active]:text-accent-foreground pointer-coarse:h-9"
              data-active={active ? "" : undefined}
              onClick={(event) => {
                if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) {
                  return;
                }
                event.preventDefault();
                router.history.push(item.to);
                onNavigate?.();
              }}
            >
              {Icon !== undefined && <Icon className="size-4 shrink-0" />}
              <span className="truncate">{item.label}</span>
            </a>
          );
        })}
      </nav>
      <div className="mt-3 flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2">
        {sidebarSlots.map((Slot, index) => (
          <Slot key={index} />
        ))}
      </div>
    </div>
  );
}

function ResizableSidebar() {
  const collapsed = useShellUi((state) => state.sidebarCollapsed);
  const asideRef = useRef<HTMLElement | null>(null);
  const widthRef = useRef(storedSidebarWidth());

  const applyWidth = useCallback((width: number) => {
    widthRef.current = width;
    asideRef.current?.style.setProperty("--resizable-width", `${width}px`);
  }, []);

  useEffect(() => {
    applyWidth(widthRef.current);
  }, [applyWidth]);

  const onPointerDown = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth = widthRef.current;
    const onMove = (moveEvent: PointerEvent) => {
      const next = Math.min(
        SIDEBAR_MAX,
        Math.max(SIDEBAR_MIN, Math.round(startWidth + moveEvent.clientX - startX)),
      );
      applyWidth(next);
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      try {
        localStorage.setItem(SIDEBAR_KEY, String(widthRef.current));
      } catch {
        // Storage may be unavailable.
      }
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }, [applyWidth]);

  const nudge = useCallback((delta: number) => {
    const next = Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, widthRef.current + delta));
    applyWidth(next);
    try {
      localStorage.setItem(SIDEBAR_KEY, String(next));
    } catch {
      // Storage may be unavailable.
    }
  }, [applyWidth]);

  return (
    <aside
      ref={asideRef}
      data-slot="sidebar"
      style={{ "--resizable-width": `${widthRef.current}px` } as CSSProperties}
      className={
        collapsed
          ? "relative hidden w-0 shrink-0 overflow-hidden border-r border-border bg-sidebar text-sidebar-foreground md:flex"
          : "relative hidden w-[var(--resizable-width)] shrink-0 border-r border-border bg-sidebar text-sidebar-foreground md:flex"
      }
      aria-label="Sidebar"
      aria-hidden={collapsed}
    >
      {!collapsed && (
        <>
          <div className="min-w-0 flex-1">
            <SidebarContent />
          </div>
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize sidebar"
            tabIndex={0}
            className="absolute inset-y-0 right-0 w-1 cursor-col-resize outline-none hover:bg-ring/40 focus-visible:bg-ring/40"
            onPointerDown={onPointerDown}
            onKeyDown={(event) => {
              if (event.key === "ArrowLeft") {
                event.preventDefault();
                nudge(-16);
              } else if (event.key === "ArrowRight") {
                event.preventDefault();
                nudge(16);
              }
            }}
          />
        </>
      )}
    </aside>
  );
}

function RightPanelBody() {
  const panels = useRegistry((state) => state.rightPanels);
  const activeName = useShellUi((state) => state.activeRightTab);
  const openRightPanel = useShellUi((state) => state.openRightPanel);
  const closeRightPanel = useShellUi((state) => state.closeRightPanel);
  const active = panels.find((panel) => panel.name === activeName) ?? panels[0];
  if (active === undefined) return null;
  const ActiveComponent = active.component;
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center gap-1 border-b border-border px-2 py-1.5">
        {panels.map((panel) => (
          <button
            key={panel.name}
            type="button"
            onClick={() => openRightPanel(panel.name)}
            aria-pressed={panel.name === active.name}
            className="inline-flex h-7 cursor-pointer items-center rounded-[var(--radius-sm)] px-2.5 text-xs font-medium text-muted-foreground hover:bg-accent hover:text-foreground aria-pressed:bg-accent aria-pressed:text-foreground pointer-coarse:h-9"
          >
            {panel.title ?? panel.name}
          </button>
        ))}
        <button
          type="button"
          aria-label="Close right panel"
          onClick={closeRightPanel}
          className="ml-auto inline-flex size-7 cursor-pointer items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          <X className="size-4" />
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-hidden">
        <ActiveComponent />
      </div>
    </div>
  );
}

function RightPanel() {
  const open = useShellUi((state) => state.rightPanelOpen);
  const closeRightPanel = useShellUi((state) => state.closeRightPanel);
  const panels = useRegistry((state) => state.rightPanels);
  const narrow = useMediaQuery("(width < 64rem)");
  if (!open || panels.length === 0) return null;
  if (narrow) {
    return (
      <Sheet open={open} onOpenChange={(next) => { if (!next) closeRightPanel(); }}>
        <SheetContent side="right" className="max-w-md p-0">
          <SheetTitle className="sr-only">Side panel</SheetTitle>
          <SheetDescription className="sr-only">Queue, lyrics or other tools.</SheetDescription>
          <RightPanelBody />
        </SheetContent>
      </Sheet>
    );
  }
  return (
    <aside
      data-slot="right-panel"
      className="hidden w-72 shrink-0 border-l border-border bg-sidebar text-sidebar-foreground lg:flex lg:flex-col"
      aria-label="Side panel"
    >
      <RightPanelBody />
    </aside>
  );
}

function MobileDrawer() {
  const open = useShellUi((state) => state.mobileDrawerOpen);
  const setOpen = useShellUi((state) => state.setMobileDrawerOpen);
  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetContent side="left" className="max-w-72 p-0">
        <SheetTitle className="sr-only">Navigation</SheetTitle>
        <SheetDescription className="sr-only">Main navigation and playlists.</SheetDescription>
        <SidebarContent onNavigate={() => setOpen(false)} />
      </SheetContent>
    </Sheet>
  );
}

function Topbar() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const setMobileDrawerOpen = useShellUi((state) => state.setMobileDrawerOpen);
  const toggleRightPanel = useShellUi((state) => state.toggleRightPanel);
  const rightPanels = useRegistry((state) => state.rightPanels);
  const topbarRight = useRegistry((state) => state.topbarRight);
  void pathname;
  return (
    <header
      data-slot="topbar"
      className="flex h-[var(--topbar-height)] shrink-0 items-center gap-1.5 border-b border-border px-3"
    >
      <Button
        variant="ghost"
        size="icon"
        className="md:hidden"
        aria-label="Open menu"
        onClick={() => setMobileDrawerOpen(true)}
      >
        <MenuIcon className="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="hidden md:inline-flex"
        aria-label="Toggle sidebar"
        title="Toggle sidebar"
        onClick={toggleSidebar}
      >
        <PanelLeft className="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        aria-label="Back"
        title="Back"
        disabled={!router.history.canGoBack()}
        onClick={() => router.history.back()}
      >
        <ChevronLeft className="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        aria-label="Forward"
        title="Forward"
        onClick={() => router.history.forward()}
      >
        <ChevronRight className="size-4" />
      </Button>
      <button
        type="button"
        data-slot="search-trigger"
        data-testid="search-trigger"
        aria-label="Open search"
        onClick={openPalette}
        className="ml-1 flex h-8 min-w-0 flex-1 max-w-md cursor-pointer items-center gap-2 rounded-[var(--control-radius)] border border-border bg-background px-3 text-sm text-muted-foreground shadow-xs transition-colors hover:bg-accent hover:text-foreground pointer-coarse:h-9"
      >
        <Search className="size-4 shrink-0" />
        <span className="truncate">Search library, playlists and commands</span>
        <span className="ml-auto hidden shrink-0 items-center gap-1 sm:flex">
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <div className="ml-auto flex items-center gap-1">
        {topbarRight.map((Slot, index) => (
          <Slot key={index} />
        ))}
        {rightPanels.length > 0 && (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Toggle right panel"
            title="Toggle right panel"
            onClick={toggleRightPanel}
          >
            <PanelRight className="size-4" />
          </Button>
        )}
        <ThemeMenu />
        <AccountMenu />
      </div>
    </header>
  );
}

function SyncProgress() {
  const syncing = useSyncStatus((state) => state.syncing);
  const firstSync = useSyncStatus((state) => state.firstSync);
  const progress = useSyncStatus((state) => state.progress);
  if (!syncing || !firstSync) return null;
  const value = progress ?? 0;
  return (
    <div
      data-slot="sync-progress"
      role="progressbar"
      aria-label="Syncing library"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value}
      className="h-1 w-full shrink-0 bg-muted"
    >
      <div
        className="h-full bg-primary transition-[width] duration-200"
        style={{ width: `${Math.max(value, 5)}%` }}
      />
    </div>
  );
}

function BottomTabBar() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const navItems = useNavItems();
  const items = navItems.slice(0, 5);
  return (
    <nav
      data-slot="bottom-tab-bar"
      aria-label="Bottom navigation"
      className="flex shrink-0 items-center justify-around border-t border-border bg-sidebar px-2 py-1.5 md:hidden"
    >
      {items.map((item) => {
        const Icon = item.icon;
        const active =
          item.to === "/"
            ? pathname === "/"
            : pathname === item.to || pathname.startsWith(`${item.to}/`);
        return (
          <a
            key={item.id}
            href={item.to}
            aria-current={active ? "page" : undefined}
            className="flex min-w-16 flex-col items-center justify-center gap-0.5 rounded-[var(--control-radius)] px-2 py-1 text-[11px] font-medium text-muted-foreground aria-[current=page]:text-foreground"
            onClick={(event) => {
              event.preventDefault();
              router.history.push(item.to);
            }}
          >
            {Icon !== undefined ? <Icon className="size-[18px]" /> : <Home className="size-[18px]" />}
            <span className="truncate">{item.label}</span>
          </a>
        );
      })}
    </nav>
  );
}

export function AppShell({ children }: { children: ReactNode }) {
  const router = useRouter();
  const blocked = useDeviceLock((state) => state.blocked);
  const playerBar = useRegistry((state) => state.playerBar);
  const miniPlayer = useRegistry((state) => state.miniPlayer);
  const paletteOpen = useShellUi((state) => state.paletteOpen);
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const setMode = useTheme((state) => state.setMode);
  const dataReady = useSession((state) => state.dataReady);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (dispatchKeyBinding(event)) event.preventDefault();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  useEffect(() => {
    const disposers = [
      useRegistry.getState().registerCommand({
        id: "shell.home",
        title: "Go to home",
        section: "Navigation",
        keywords: ["library", "start"],
        icon: Home,
        run: () => router.history.push("/"),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.open-palette",
        title: "Open command palette",
        section: "General",
        keywords: ["search", "find", "go to"],
        icon: Search,
        shortcut: "Ctrl+K",
        run: () => openPalette(),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.toggle-sidebar",
        title: "Toggle sidebar",
        section: "View",
        keywords: ["collapse", "nav"],
        icon: PanelLeft,
        run: () => toggleSidebar(),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.shortcuts",
        title: "Show keyboard shortcuts",
        section: "Help",
        keywords: ["keys", "help", "?"],
        icon: Kbd,
        shortcut: "?",
        run: () => useShellUi.getState().setHelpOpen(true),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.theme-system",
        title: "Use system theme",
        section: "Theme",
        keywords: ["appearance", "auto"],
        icon: Monitor,
        run: () => setMode("system"),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.theme-light",
        title: "Use light theme",
        section: "Theme",
        keywords: ["appearance", "day"],
        icon: Sun,
        run: () => setMode("light"),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.theme-dark",
        title: "Use dark theme",
        section: "Theme",
        keywords: ["appearance", "night"],
        icon: Moon,
        run: () => setMode("dark"),
      }),
      useRegistry.getState().registerCommand({
        id: "shell.logout",
        title: "Log out",
        section: "Account",
        keywords: ["sign out", "exit"],
        icon: LogOut,
        run: () => logout(),
      }),
      useRegistry.getState().registerKeybinding({
        id: "shell.palette",
        keys: ["Ctrl+K", "Cmd+K"],
        scope: "global",
        description: "Open command palette",
        command: "shell.open-palette",
      }),
      useRegistry.getState().registerKeybinding({
        id: "shell.search",
        keys: "/",
        scope: "global",
        description: "Search library",
        handler: () => openPalette(),
      }),
      useRegistry.getState().registerKeybinding({
        id: "shell.help",
        keys: "?",
        scope: "global",
        description: "Show keyboard shortcuts",
        handler: () => useShellUi.getState().setHelpOpen(true),
      }),
    ];
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [router, openPalette, toggleSidebar, setMode]);

  return (
    <div className="flex h-full min-h-0 flex-col bg-background text-foreground">
      {blocked && (
        <div
          role="status"
          className="flex shrink-0 items-center justify-center gap-3 border-b border-border bg-muted px-3 py-2 text-sm"
        >
          <span>mukke is open in another tab</span>
          <Button size="sm" variant="outline" onClick={takeOverDevice}>
            Use here
          </Button>
        </div>
      )}
      <div className="flex min-h-0 flex-1">
        <ResizableSidebar />
        <div className="flex min-w-0 flex-1 flex-col">
          <Topbar />
          <SyncProgress />
          <div className="flex min-h-0 flex-1">
            <main className="min-w-0 flex-1 overflow-auto">
              {dataReady ? (
                children
              ) : (
                <div className="grid h-full place-items-center">
                  <Spinner />
                </div>
              )}
            </main>
            <RightPanel />
          </div>
          <footer
            data-slot="player-bar"
            style={{ height: "var(--player-height)" }}
            className="glass hidden shrink-0 items-center border-t border-border md:flex"
          >
            {playerBar.length === 0 ? (
              <span className="px-4 text-sm text-muted-foreground">Nothing playing</span>
            ) : (
              <div className="flex h-full w-full items-center">
                {playerBar.map((Slot, index) => (
                  <Slot key={index} />
                ))}
              </div>
            )}
          </footer>
          <div
            data-slot="mini-player-slot"
            className="flex min-h-14 shrink-0 items-center border-t border-border md:hidden"
          >
            {miniPlayer.map((Slot, index) => (
              <Slot key={index} />
            ))}
          </div>
        </div>
      </div>
      <BottomTabBar />
      <MobileDrawer />
      <ShortcutHelp />
      {paletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette />
        </Suspense>
      )}
    </div>
  );
}
