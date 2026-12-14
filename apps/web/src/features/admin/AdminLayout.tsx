import { Outlet, useRouter, useRouterState } from "@tanstack/react-router";
import { KeyRound, Library, ShieldAlert, Users } from "lucide-react";
import { useSession } from "../../data/session";
import { EmptyState } from "../../ui/empty-state";
import { cn } from "../../ui/utils";

const TABS = [
  { to: "/admin/users", label: "Users", icon: Users },
  { to: "/admin/guest-pins", label: "Guest PINs", icon: KeyRound },
  { to: "/admin/library", label: "Library scan", icon: Library },
] as const;

export function AdminLayout() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const role = useSession((state) => state.user?.role);

  if (role !== "admin") {
    return (
      <div className="p-6">
        <EmptyState
          icon={<ShieldAlert className="size-5" />}
          title="Admins only"
          description="This page is only available to administrators."
        />
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="shrink-0 border-b border-border px-4 pt-4 sm:px-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Admin</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            Manage accounts, guest access and the library scan.
          </p>
        </div>
        <nav aria-label="Admin sections" className="mt-3 flex gap-1 overflow-x-auto">
          {TABS.map((tab) => {
            const Icon = tab.icon;
            const active = pathname === tab.to || pathname.startsWith(`${tab.to}/`);
            return (
              <a
                key={tab.to}
                href={tab.to}
                data-testid={`admin-tab-${tab.to.split("/").pop() ?? ""}`}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "inline-flex h-9 shrink-0 items-center gap-2 border-b-2 border-transparent px-3 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground",
                  active && "border-primary text-foreground",
                )}
                onClick={(event) => {
                  if (
                    event.metaKey ||
                    event.ctrlKey ||
                    event.shiftKey ||
                    event.altKey ||
                    event.button !== 0
                  ) {
                    return;
                  }
                  event.preventDefault();
                  router.history.push(tab.to);
                }}
              >
                <Icon className="size-4" />
                {tab.label}
              </a>
            );
          })}
        </nav>
      </header>
      <div className="min-h-0 flex-1 overflow-auto">
        <Outlet />
      </div>
    </div>
  );
}
