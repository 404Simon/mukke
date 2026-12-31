import { useRouterState } from "@tanstack/react-router";
import { useCallback, useRef, type CSSProperties, type PointerEvent } from "react";
import { cn } from "../ui/utils";
import { AccountButton } from "./account-menu";
import { useRegistry, type NavItem } from "./registry";
import { useShellUi } from "./ui-state";
import { useNavItems, useNavLink } from "./use-nav";

const SIDEBAR_KEY = "mukke-sidebar-width";
const SIDEBAR_MIN = 200;
const SIDEBAR_MAX = 420;
const SIDEBAR_DEFAULT = 264;
const KEY_STEP = 16;

function clampWidth(width: number): number {
  return Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(width)));
}

function storedWidth(): number {
  try {
    return clampWidth(Number(localStorage.getItem(SIDEBAR_KEY) ?? SIDEBAR_DEFAULT));
  } catch {
    return SIDEBAR_DEFAULT;
  }
}

export function Logo({ className }: { className?: string }) {
  return (
    <span className={cn("poster inline-block bg-primary px-2 pt-1.5 pb-1 text-primary-foreground", className)}>
      mukke
    </span>
  );
}

function SidebarLink({ item }: { item: NavItem }) {
  const Icon = item.icon;
  return (
    <a
      {...useNavLink(item.to)}
      data-nav-id={item.id}
      className="flex h-(--control-h) items-center gap-3 rounded-md px-3 text-sm font-semibold text-muted-foreground hover:bg-foreground/7 hover:text-foreground aria-[current=page]:bg-foreground/10 aria-[current=page]:text-foreground"
    >
      <Icon className="size-(--icon) shrink-0" />
      <span className="truncate">{item.label}</span>
    </a>
  );
}

function SidebarNav() {
  const main = useNavItems("main").filter((item) => item.phoneOnly !== true);
  const library = useNavItems("library");
  const slots = useRegistry((state) => state.sidebar);
  return (
    <>
      <div className="flex h-(--topbar-height) shrink-0 items-center px-4 pt-1">
        <Logo className="text-2xl" />
      </div>
      <div className="no-scrollbar flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-2 pt-2 pb-4">
        <nav aria-label="Main navigation" className="flex flex-col gap-6">
          <div className="flex flex-col gap-0.5">
            {main.map((item) => (
              <SidebarLink key={item.id} item={item} />
            ))}
          </div>
          <div className="flex flex-col gap-0.5">
            {library.map((item) => (
              <SidebarLink key={item.id} item={item} />
            ))}
          </div>
        </nav>
        {slots.map((Slot, index) => (
          <Slot key={index} />
        ))}
      </div>
      <div className="shrink-0 px-2 pt-1">
        <AccountButton variant="row" />
      </div>
    </>
  );
}

export function Sidebar() {
  const collapsed = useShellUi((state) => state.sidebarCollapsed);
  const asideRef = useRef<HTMLElement | null>(null);
  const widthRef = useRef(storedWidth());

  const resize = useCallback((width: number) => {
    widthRef.current = clampWidth(width);
    asideRef.current?.style.setProperty("--resizable-width", `${widthRef.current}px`);
  }, []);

  const save = useCallback(() => {
    try {
      localStorage.setItem(SIDEBAR_KEY, String(widthRef.current));
    } catch {
      // Storage may be unavailable.
    }
  }, []);

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const left = asideRef.current?.getBoundingClientRect().left ?? 0;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) resize(event.clientX - left);
  };

  if (collapsed) return null;
  return (
    <aside
      ref={asideRef}
      data-slot="sidebar"
      aria-label="Sidebar"
      style={{ "--resizable-width": `${widthRef.current}px` } as CSSProperties}
      className="relative flex w-(--resizable-width) shrink-0 flex-col pl-[env(safe-area-inset-left)]"
    >
      <SidebarNav />
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize sidebar"
        aria-valuenow={widthRef.current}
        tabIndex={0}
        className="absolute inset-y-2 -right-1.5 z-10 w-2 cursor-col-resize touch-none rounded-full hover:bg-foreground/15"
        onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
        onPointerMove={onPointerMove}
        onPointerUp={save}
        onKeyDown={(event) => {
          if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
          event.preventDefault();
          resize(widthRef.current + (event.key === "ArrowLeft" ? -KEY_STEP : KEY_STEP));
          save();
        }}
      />
    </aside>
  );
}

function RailLink({ item }: { item: NavItem }) {
  const Icon = item.icon;
  return (
    <a
      {...useNavLink(item.to)}
      data-nav-id={item.id}
      title={item.label}
      className="flex w-full shrink-0 flex-col items-center gap-1 rounded-lg py-2 text-[11px] font-semibold text-muted-foreground hover:bg-foreground/7 hover:text-foreground aria-[current=page]:bg-foreground/10 aria-[current=page]:text-foreground"
    >
      <Icon className="size-(--icon)" />
      <span className="max-w-full truncate px-0.5">{item.label}</span>
    </a>
  );
}

export function NavRail() {
  const main = useNavItems("main").filter((item) => item.phoneOnly !== true);
  const library = useNavItems("library");
  return (
    <nav
      data-slot="nav-rail"
      aria-label="Main navigation"
      className="no-scrollbar flex w-[calc(5rem+env(safe-area-inset-left))] shrink-0 flex-col items-center gap-0.5 overflow-y-auto pt-[max(0.5rem,env(safe-area-inset-top))] pr-1 pb-2 pl-[calc(0.5rem+env(safe-area-inset-left))]"
    >
      <AccountButton variant="icon" />
      <span className="h-2 shrink-0" />
      {[...main, ...library].map((item) => (
        <RailLink key={item.id} item={item} />
      ))}
    </nav>
  );
}

function TabLink({ item, active }: { item: NavItem; active: boolean }) {
  const Icon = item.icon;
  const link = useNavLink(item.to);
  return (
    <a
      {...link}
      aria-current={active ? "page" : link["aria-current"]}
      data-nav-id={item.id}
      className="group flex min-w-0 flex-1 flex-col items-center gap-0.5 pt-2 pb-1 text-[11px] font-semibold text-muted-foreground aria-[current=page]:text-foreground"
    >
      <span className="relative isolate grid h-7 w-14 place-items-center transition-colors duration-(--quick) before:absolute before:inset-0 before:-z-10 before:scale-x-50 before:rounded-full before:bg-primary before:opacity-0 before:transition-[scale,opacity] before:duration-(--move) before:ease-(--ease-out) group-aria-[current=page]:text-primary-foreground group-aria-[current=page]:before:scale-x-100 group-aria-[current=page]:before:opacity-100">
        <Icon className="size-(--icon)" />
      </span>
      <span className="max-w-full truncate">{item.label}</span>
    </a>
  );
}

export function TabBar() {
  const items = useNavItems("main");
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const currentRef = useRef("library");
  currentRef.current = items.find((item) => item.to === pathname)?.id ?? currentRef.current;
  return (
    <nav
      data-slot="bottom-tab-bar"
      aria-label="Main navigation"
      className="flex shrink-0 px-2 pb-[max(0.25rem,env(safe-area-inset-bottom))]"
    >
      {items.map((item) => (
        <TabLink key={item.id} item={item} active={item.id === currentRef.current} />
      ))}
    </nav>
  );
}
