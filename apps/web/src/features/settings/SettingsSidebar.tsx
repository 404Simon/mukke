import { useRouter, useRouterState } from "@tanstack/react-router";
import { KeyRound, Library, Settings, Users } from "lucide-react";
import { useSession } from "../../data/session";
import { useShellUi } from "../../shell/ui-state";
import { cn } from "../../ui/utils";

function NavLink({
  id,
  label,
  to,
  icon: Icon,
  active,
  onNavigate,
}: {
  id: string;
  label: string;
  to: string;
  icon: typeof Settings;
  active: boolean;
  onNavigate: (to: string) => void;
}) {
  return (
    <a
      href={to}
      data-nav-id={id}
      data-testid={`nav-${id}`}
      aria-current={active ? "page" : undefined}
      className={cn(
        "relative flex min-h-(--control-h) items-center gap-2 rounded-[var(--control-radius)] px-2.5 text-sm text-sidebar-foreground/80 hover:bg-accent hover:text-accent-foreground after:absolute after:top-1/2 after:left-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']",
        active && "bg-accent text-accent-foreground",
      )}
      onClick={(event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) {
          return;
        }
        event.preventDefault();
        onNavigate(to);
      }}
    >
      <Icon className="size-4 shrink-0 text-muted-foreground" />
      <span className="truncate">{label}</span>
    </a>
  );
}

export function SettingsSidebar() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const role = useSession((state) => state.user?.role);
  if (role === undefined) return null;

  function navigate(to: string) {
    router.history.push(to);
    useShellUi.getState().setMobileDrawerOpen(false);
  }

  const isActive = (to: string) => pathname === to || pathname.startsWith(`${to}/`);

  return (
    <section aria-label="Settings and admin" className="flex min-h-0 flex-col gap-0.5">
      <h2 className="px-2.5 py-1 text-xs font-medium uppercase tracking-wide text-muted-foreground">
        Settings
      </h2>
      <NavLink
        id="settings"
        label="Settings"
        to="/settings"
        icon={Settings}
        active={isActive("/settings")}
        onNavigate={navigate}
      />
      {role === "admin" && (
        <>
          <h2 className="mt-2 px-2.5 py-1 text-xs font-medium uppercase tracking-wide text-muted-foreground">
            Admin
          </h2>
          <NavLink
            id="admin-users"
            label="Users"
            to="/admin/users"
            icon={Users}
            active={isActive("/admin/users")}
            onNavigate={navigate}
          />
          <NavLink
            id="admin-guest-pins"
            label="Guest PINs"
            to="/admin/guest-pins"
            icon={KeyRound}
            active={isActive("/admin/guest-pins")}
            onNavigate={navigate}
          />
          <NavLink
            id="admin-library"
            label="Library scan"
            to="/admin/library"
            icon={Library}
            active={isActive("/admin/library")}
            onNavigate={navigate}
          />
        </>
      )}
    </section>
  );
}
