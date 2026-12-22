import { useRouter, useRouterState } from "@tanstack/react-router";
import { Menu as MenuPrimitive } from "@base-ui/react/menu";
import {
  Check,
  ChevronLeft,
  Ellipsis,
  Home,
  Keyboard,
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
import { cn } from "../ui/utils";
import { loadExtensions } from "./extension";
import { useLayoutMode, useMediaQuery, type LayoutMode } from "./media";
import { dispatchKeyBinding, useRegistry, type NavItem } from "./registry";
import { RouteSkeleton } from "./route-skeleton";
import { ShortcutHelp } from "./shortcut-help";
import { useTheme, type ThemeMode } from "./theme";
import { useShellUi } from "./ui-state";

loadExtensions();

const CommandPalette = lazy(() => import("./command-palette"));

const SIDEBAR_KEY = "mukke-sidebar-width";
const SIDEBAR_MIN = 180;
const SIDEBAR_MAX = 420;
const SIDEBAR_DEFAULT = 256;
const HIT_AREA =
  "after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']";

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
  { mode: "light", label: "Light" },
  { mode: "dark", label: "Dark" },
  { mode: "system", label: "System" },
];

function ThemeIcon({ mode }: { mode: ThemeMode }) {
  if (mode === "light") return <Sun className="size-(--icon)" />;
  if (mode === "dark") return <Moon className="size-(--icon)" />;
  return <Monitor className="size-(--icon)" />;
}

function AccountMenu() {
  const user = useSession((state) => state.user);
  const themeMode = useTheme((state) => state.mode);
  const setThemeMode = useTheme((state) => state.setMode);
  const setHelpOpen = useShellUi((state) => state.setHelpOpen);
  const showShortcuts = useMediaQuery("(hover: hover) and (pointer: fine)");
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
        <UserIcon className="size-(--icon)" />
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
        <MenuLabel>Theme</MenuLabel>
        <MenuPrimitive.RadioGroup
          aria-label="Theme"
          value={themeMode}
          onValueChange={(value: unknown) => {
            if (value === "light" || value === "dark" || value === "system") setThemeMode(value);
          }}
        >
          {THEME_OPTIONS.map((option) => (
            <MenuPrimitive.RadioItem
              key={option.mode}
              value={option.mode}
              closeOnClick
              className={`relative flex min-h-(--control-h) cursor-pointer select-none items-center gap-2 rounded-[var(--radius-sm)] px-2 text-sm outline-none data-[highlighted]:bg-accent data-[highlighted]:text-accent-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-64 ${HIT_AREA}`}
            >
              <ThemeIcon mode={option.mode} />
              <span className="flex-1">{option.label}</span>
              {themeMode === option.mode && <Check className="size-(--icon)" />}
            </MenuPrimitive.RadioItem>
          ))}
        </MenuPrimitive.RadioGroup>
        <MenuSeparator />
        {showShortcuts && (
          <MenuItem onClick={() => setHelpOpen(true)}>
            <Keyboard className="size-(--icon)" />
            Keyboard shortcuts
          </MenuItem>
        )}
        <MenuItem onClick={() => void logout()}>
          <LogOut className="size-(--icon)" />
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

function NavLink({
  item,
  variant,
  onNavigate,
}: {
  item: NavItem;
  variant: "sidebar" | "rail" | "tab";
  onNavigate?: () => void;
}) {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const Icon = item.icon ?? (variant === "tab" ? Home : undefined);
  const active =
    item.to === "/" ? pathname === "/" : pathname === item.to || pathname.startsWith(`${item.to}/`);
  const preload = () => {
    void router.preloadRoute({ to: item.to });
  };
  return (
    <a
      href={item.to}
      aria-current={active ? "page" : undefined}
      data-nav-id={item.id}
      data-active={active ? "" : undefined}
      onPointerDown={preload}
      onFocus={preload}
      onClick={(event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) {
          return;
        }
        event.preventDefault();
        router.history.push(item.to);
        onNavigate?.();
      }}
      className={cn(
        variant === "sidebar" &&
          "flex min-h-(--control-h) items-center gap-2.5 rounded-[var(--control-radius)] px-2.5 text-sm font-medium text-sidebar-foreground/80 hover:bg-accent hover:text-accent-foreground active:bg-accent data-[active]:bg-accent data-[active]:text-accent-foreground",
        variant === "rail" &&
          "flex h-[calc(var(--control-h)+16px)] min-h-(--control-h) flex-col items-center justify-center gap-1 rounded-[var(--control-radius)] px-1 text-[11px] font-medium text-sidebar-foreground/80 hover:bg-accent hover:text-accent-foreground active:bg-accent data-[active]:bg-accent data-[active]:text-accent-foreground",
        variant === "tab" &&
          "flex min-h-(--control-h) min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-[var(--control-radius)] px-1 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground active:text-foreground data-[active]:text-foreground",
        "relative",
        HIT_AREA,
      )}
    >
      {Icon !== undefined && <Icon className="size-(--icon) shrink-0" />}
      <span className={variant === "sidebar" ? "truncate" : "max-w-full truncate"}>{item.label}</span>
    </a>
  );
}

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  const navItems = useNavItems();
  const sidebarSlots = useRegistry((state) => state.sidebar);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex h-[var(--topbar-height)] shrink-0 items-center gap-2 px-[var(--sidebar-content-inset)]">
        <span className="grid size-7 place-items-center rounded-[var(--control-radius)] bg-primary text-primary-foreground">
          <Music2 className="size-(--icon)" />
        </span>
        <span className="text-base font-semibold tracking-tight">mukke</span>
      </div>
      <nav className="flex flex-col gap-0.5 px-2" aria-label="Main navigation">
        {navItems.map((item) => (
          <NavLink key={item.id} item={item} variant="sidebar" onNavigate={onNavigate} />
        ))}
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
  const coarse = useMediaQuery("(pointer: coarse)");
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
          ? "relative flex w-0 shrink-0 overflow-hidden border-r border-border bg-sidebar text-sidebar-foreground"
          : "relative flex w-[var(--resizable-width)] shrink-0 border-r border-border bg-sidebar pl-[env(safe-area-inset-left)] text-sidebar-foreground"
      }
      aria-label="Sidebar"
      aria-hidden={collapsed}
    >
      {!collapsed && (
        <>
          <div className="min-w-0 flex-1">
            <SidebarContent />
          </div>
          {!coarse && (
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
          )}
        </>
      )}
    </aside>
  );
}

function NavRail() {
  const setMobileDrawerOpen = useShellUi((state) => state.setMobileDrawerOpen);
  const navItems = useNavItems();
  return (
    <nav
      data-slot="nav-rail"
      aria-label="Main navigation"
      className="flex w-16 shrink-0 flex-col border-r border-border bg-sidebar pl-[env(safe-area-inset-left)] text-sidebar-foreground"
    >
      <Button
        variant="ghost"
        size="icon"
        className="mx-auto mt-2 size-(--control-h)"
        aria-label="Open menu"
        onClick={() => setMobileDrawerOpen(true)}
      >
        <MenuIcon className="size-(--icon)" />
      </Button>
      <div className="mt-2 flex flex-col gap-1 px-1">
        {navItems.map((item) => (
          <NavLink key={item.id} item={item} variant="rail" />
        ))}
      </div>
    </nav>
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
            className={cn(
              "relative inline-flex h-(--control-h) min-h-(--control-h) cursor-pointer items-center rounded-[var(--radius-sm)] px-2.5 text-xs font-medium text-muted-foreground hover:bg-accent hover:text-foreground aria-pressed:bg-accent aria-pressed:text-foreground",
              HIT_AREA,
            )}
          >
            {panel.title ?? panel.name}
          </button>
        ))}
        <button
          type="button"
          aria-label="Close right panel"
          onClick={closeRightPanel}
          className={cn(
            "relative ml-auto inline-flex size-(--control-h) min-h-(--control-h) min-w-(--control-h) cursor-pointer items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground",
            HIT_AREA,
          )}
        >
          <X className="size-(--icon)" />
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
  const panels = useRegistry((state) => state.rightPanels);
  if (!open || panels.length === 0) return null;
  return (
    <aside
      data-slot="right-panel"
      className="flex w-72 shrink-0 flex-col border-l border-border bg-sidebar text-sidebar-foreground"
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

function Topbar({ mode, shortLandscape }: { mode: LayoutMode; shortLandscape: boolean }) {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const setMobileDrawerOpen = useShellUi((state) => state.setMobileDrawerOpen);
  const toggleRightPanel = useShellUi((state) => state.toggleRightPanel);
  const rightPanels = useRegistry((state) => state.rightPanels);
  const topbarRight = useRegistry((state) => state.topbarRight);
  void pathname;
  const preloadPalette = () => {
    void import("./command-palette");
  };
  return (
    <header
      data-slot="topbar"
      className="flex min-h-[var(--topbar-height)] shrink-0 items-center gap-1.5 border-b border-border pl-[max(0.75rem,env(safe-area-inset-left))] pr-[max(0.75rem,env(safe-area-inset-right))] pt-[env(safe-area-inset-top)]"
    >
      {mode === "phone" && shortLandscape && (
        <Button
          variant="ghost"
          size="icon"
          aria-label="Open menu"
          onClick={() => setMobileDrawerOpen(true)}
        >
          <MenuIcon className="size-(--icon)" />
        </Button>
      )}
      {mode === "full" && (
        <Button
          variant="ghost"
          size="icon"
          aria-label="Toggle sidebar"
          title="Toggle sidebar"
          onClick={toggleSidebar}
        >
          <PanelLeft className="size-(--icon)" />
        </Button>
      )}
      {router.history.canGoBack() && (
        <Button
          variant="ghost"
          size="icon"
          aria-label="Back"
          title="Back"
          onClick={() => router.history.back()}
        >
          <ChevronLeft className="size-(--icon)" />
        </Button>
      )}
      <button
        type="button"
        data-slot="search-trigger"
        data-testid="search-trigger"
        aria-label="Open search"
        onClick={openPalette}
        onPointerDown={preloadPalette}
        onFocus={preloadPalette}
        className={cn(
          "relative ml-1 flex h-(--control-h) min-h-(--control-h) min-w-0 flex-1 max-w-md cursor-pointer items-center gap-2 rounded-[var(--control-radius)] border border-border bg-background px-3 text-sm text-muted-foreground shadow-xs hover:bg-accent hover:text-foreground",
          HIT_AREA,
        )}
      >
        <Search className="size-(--icon) shrink-0" />
        <span className="truncate sm:hidden">Search</span>
        <span className="hidden truncate sm:inline">Search library, playlists and commands</span>
        <span className="ml-auto hidden shrink-0 items-center gap-1 sm:flex">
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <div className="ml-auto flex items-center gap-1">
        {topbarRight.map((Slot, index) => (
          <Slot key={index} />
        ))}
        {mode !== "phone" && rightPanels.length > 0 && (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Toggle right panel"
            title="Toggle right panel"
            onClick={toggleRightPanel}
          >
            <PanelRight className="size-(--icon)" />
          </Button>
        )}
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
  const navItems = useNavItems();
  const setMobileDrawerOpen = useShellUi((state) => state.setMobileDrawerOpen);
  const shortLandscape = useMediaQuery("(max-height: 30rem)");
  if (shortLandscape) return null;
  return (
    <nav
      data-slot="bottom-tab-bar"
      aria-label="Bottom navigation"
      className="flex shrink-0 items-center border-t border-border bg-sidebar px-2 pb-[max(0.375rem,env(safe-area-inset-bottom))] pt-1.5"
    >
      {navItems.slice(0, 4).map((item) => (
        <NavLink key={item.id} item={item} variant="tab" />
      ))}
      <button
        type="button"
        aria-label="More"
        onClick={() => setMobileDrawerOpen(true)}
        className={cn(
          "relative flex min-h-(--control-h) min-w-0 flex-1 cursor-pointer flex-col items-center justify-center gap-0.5 rounded-[var(--control-radius)] px-1 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground",
          HIT_AREA,
        )}
      >
        <Ellipsis className="size-(--icon)" />
        <span className="max-w-full truncate">More</span>
      </button>
    </nav>
  );
}

export function AppShell({ children }: { children: ReactNode }) {
  const router = useRouter();
  const blocked = useDeviceLock((state) => state.blocked);
  const playerBar = useRegistry((state) => state.playerBar);
  const mode = useLayoutMode();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const shortLandscape = useMediaQuery("(max-height: 30rem)");
  const paletteOpen = useShellUi((state) => state.paletteOpen);
  const openPalette = useShellUi((state) => state.openPalette);
  const toggleSidebar = useShellUi((state) => state.toggleSidebar);
  const setMode = useTheme((state) => state.setMode);
  const dataReady = useSession((state) => state.dataReady);
  const firstSync = useSyncStatus((state) => state.syncing && state.firstSync);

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
        {mode === "full" && <ResizableSidebar />}
        {mode === "rail" && <NavRail />}
        <div className="flex min-w-0 flex-1 flex-col">
          {!(mode === "phone" && pathname === "/now-playing") && (
            <Topbar mode={mode} shortLandscape={shortLandscape} />
          )}
          <SyncProgress />
          <div className="flex min-h-0 flex-1">
            <main className="min-w-0 flex-1 overflow-auto">
              {dataReady && !firstSync ? children : <RouteSkeleton />}
            </main>
            {mode !== "phone" && <RightPanel />}
          </div>
          {pathname !== "/now-playing" && (
            <footer
              data-slot="player-bar"
              className={cn(
                "@container flex h-auto min-h-14 shrink-0 items-center border-t border-border bg-background md:h-[var(--player-height)]",
                (mode !== "phone" || shortLandscape) && "pb-[env(safe-area-inset-bottom)]",
              )}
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
          )}
        </div>
      </div>
      {mode === "phone" && pathname !== "/now-playing" && <BottomTabBar />}
      {mode !== "full" && <MobileDrawer />}
      <ShortcutHelp />
      {paletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette />
        </Suspense>
      )}
    </div>
  );
}
