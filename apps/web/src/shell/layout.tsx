import { useCanGoBack, useRouter, useRouterState } from "@tanstack/react-router";
import {
  ArrowLeft,
  Home,
  LogOut,
  Monitor,
  Moon,
  PanelLeft,
  Search,
  Sun,
  X,
} from "lucide-react";
import { lazy, Suspense, useEffect, type ReactNode } from "react";
import { logout, useSession } from "../data/session";
import { useSyncStatus } from "../data/sync";
import { takeOverDevice, useDeviceLock } from "../data/ws";
import { useSimilarityAvailable } from "../features/library/similar";
import { Button } from "../ui/button";
import { Kbd } from "../ui/kbd";
import { pillClass, pillGroupClass } from "../ui/tabs";
import { cn } from "../ui/utils";
import { AccountButton } from "./account-menu";
import { loadExtensions } from "./extension";
import { useLayoutMode, type LayoutMode } from "./media";
import { NavRail, Sidebar, TabBar } from "./navigation";
import { useNowPlayingOpen } from "./now-playing";
import { dispatchKeyBinding, useRegistry } from "./registry";
import { RouteSkeleton } from "./route-skeleton";
import { ShortcutHelp } from "./shortcut-help";
import { useTheme } from "./theme";
import { useShellUi } from "./ui-state";
import { useNavItems } from "./use-nav";

loadExtensions();

const CommandPalette = lazy(() => import("./command-palette"));

function RightPanel() {
  const open = useShellUi((state) => state.rightPanelOpen);
  const similarity = useSimilarityAvailable();
  const panels = useRegistry((state) => state.rightPanels).filter(
    (panel) => similarity || panel.needsSimilarity !== true,
  );
  const activeName = useShellUi((state) => state.activeRightTab);
  const openRightPanel = useShellUi((state) => state.openRightPanel);
  const closeRightPanel = useShellUi((state) => state.closeRightPanel);
  const active = panels.find((panel) => panel.name === activeName) ?? panels[0];
  if (!open || active === undefined) return null;
  const ActiveComponent = active.component;
  return (
    <aside
      data-slot="right-panel"
      aria-label="Side panel"
      className="flex w-[min(24rem,42%)] shrink-0 flex-col overflow-hidden rounded-xl bg-background"
    >
      <div className="flex shrink-0 items-center gap-1 p-3 pb-2">
        <div className={cn(pillGroupClass, "flex-1")}>
          {panels.map((panel) => (
            <button
              key={panel.name}
              type="button"
              onClick={() => openRightPanel(panel.name)}
              aria-pressed={panel.name === active.name}
              className={pillClass}
            >
              {panel.title ?? panel.name}
            </button>
          ))}
        </div>
        <Button variant="ghost" size="icon" aria-label="Close side panel" onClick={closeRightPanel}>
          <X />
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-hidden">
        <ActiveComponent />
      </div>
    </aside>
  );
}

function Topbar({ mode, tabRoot }: { mode: LayoutMode; tabRoot: boolean }) {
  const router = useRouter();
  const canGoBack = useCanGoBack();
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const collapsed = useShellUi((state) => state.sidebarCollapsed);
  const preloadPalette = () => {
    void import("./command-palette");
  };
  return (
    <header
      data-slot="topbar"
      className="pointer-events-none absolute inset-x-0 top-0 z-30 flex [view-transition-name:topbar] h-[calc(var(--topbar-height)+env(safe-area-inset-top))] items-center gap-2 pt-[env(safe-area-inset-top)] pr-[max(0.75rem,env(safe-area-inset-right))] pl-3 *:pointer-events-auto"
    >
      {mode === "full" && collapsed && (
        <Button variant="outline" size="icon" aria-label="Show sidebar" onClick={toggleSidebar}>
          <PanelLeft />
        </Button>
      )}
      {canGoBack && !(mode === "phone" && tabRoot) && (
        <Button
          variant="outline"
          size="icon"
          aria-label="Back"
          title="Back"
          onClick={() => router.history.back()}
        >
          <ArrowLeft />
        </Button>
      )}
      <span className="pointer-events-none! flex-1" />
      {mode === "phone" ? (
        tabRoot && <AccountButton variant="icon" />
      ) : (
        <button
          type="button"
          data-slot="search-trigger"
          data-testid="search-trigger"
          aria-label="Open search"
          onClick={openPalette}
          onPointerDown={preloadPalette}
          onFocus={preloadPalette}
          className="flex h-(--control-h) w-60 cursor-pointer items-center gap-2.5 rounded-full bg-muted px-4 text-sm font-medium text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          <Search className="size-4 shrink-0" />
          Search
          <Kbd className="ml-auto [@media(pointer:coarse)]:hidden">Ctrl K</Kbd>
        </button>
      )}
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
      className="absolute inset-x-0 top-0 z-40 h-1"
    >
      <div
        className="h-full bg-primary origin-left transition-transform duration-200"
        style={{ transform: `scaleX(${Math.max(value, 5) / 100})` }}
      />
    </div>
  );
}

function DeviceLockBanner() {
  const blocked = useDeviceLock((state) => state.blocked);
  if (!blocked) return null;
  return (
    <div
      role="status"
      className="flex shrink-0 items-center justify-center gap-3 bg-primary px-3 py-2 text-sm font-semibold text-primary-foreground"
    >
      mukke is open in another tab
      <Button size="sm" variant="secondary" onClick={takeOverDevice}>
        Use here
      </Button>
    </div>
  );
}

function useShellCommands() {
  const router = useRouter();
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const setMode = useTheme((state) => state.setMode);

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
}

export function AppShell({ children }: { children: ReactNode }) {
  useShellCommands();
  const mode = useLayoutMode();
  const playerBar = useRegistry((state) => state.playerBar);
  const hosts = useRegistry((state) => state.hosts);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const paletteOpen = useShellUi((state) => state.paletteOpen);
  const ready = useSession((state) => state.dataReady);
  const firstSync = useSyncStatus((state) => state.syncing && state.firstSync);
  const tabRoot = useNavItems("main").some((item) => item.to === pathname);
  const immersive = pathname === "/now-playing";
  const nowPlayingOpen = useNowPlayingOpen();
  const phone = mode === "phone";
  const content = ready && !firstSync ? children : <RouteSkeleton />;

  return (
    <div className="flex h-full min-h-0 flex-col bg-sidebar">
      <DeviceLockBanner />
      <SyncProgress />
      <div className="relative min-h-0 flex-1 overflow-hidden">
        {immersive ? (
          <main className="h-full">{content}</main>
        ) : (
          <div inert={nowPlayingOpen} className="flex h-full flex-col">
            <div className={cn("flex min-h-0 flex-1", !phone && "gap-2 pt-2 pr-2")}>
              {mode === "full" && <Sidebar />}
              {mode === "rail" && <NavRail />}
              <div
                className={cn(
                  "relative min-w-0 flex-1 overflow-hidden bg-background",
                  !phone && "rounded-xl first:ml-2",
                  phone && tabRoot && "[--page-top:0.25rem]",
                )}
              >
                <Topbar mode={mode} tabRoot={tabRoot} />
                <main className="h-full [view-transition-name:page]">{content}</main>
              </div>
              {!phone && <RightPanel />}
            </div>
            <footer data-slot="player-bar" className={cn("shrink-0", phone ? "px-2 pt-2" : "p-2 pb-[max(0.5rem,env(safe-area-inset-bottom))]")}>
              {playerBar.map((Slot, index) => (
                <Slot key={index} />
              ))}
            </footer>
            {phone && <TabBar />}
          </div>
        )}
        {hosts.map((Host, index) => (
          <Host key={index} />
        ))}
      </div>
      <ShortcutHelp />
      {paletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette />
        </Suspense>
      )}
    </div>
  );
}
