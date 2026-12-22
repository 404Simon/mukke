import { Outlet } from "@tanstack/react-router";
import { KeyRound, Library, ShieldAlert, Users } from "lucide-react";
import { useSession } from "../../data/session";
import { useNavLink } from "../../shell/use-nav";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { pillClass, pillGroupClass } from "../../ui/tabs";

const TABS = [
  { to: "/admin/users", label: "Users", icon: Users },
  { to: "/admin/guest-pins", label: "Guest PINs", icon: KeyRound },
  { to: "/admin/library", label: "Library scan", icon: Library },
] as const;

function AdminTab({ to, label, icon: Icon }: (typeof TABS)[number]) {
  return (
    <a {...useNavLink(to)} data-testid={`admin-tab-${to.split("/").pop()}`} className={pillClass}>
      <Icon className="size-4" />
      {label}
    </a>
  );
}

export function AdminLayout() {
  const role = useSession((state) => state.user?.role);

  if (role !== "admin") {
    return (
      <Page id="admin-page">
        <EmptyState
          className="pt-32"
          icon={<ShieldAlert />}
          title="Admins only"
          description="This page is only available to administrators."
        />
      </Page>
    );
  }

  return (
    <Page id="admin-page" title="Admin">
      <PageHeader title="Admin">
        <nav aria-label="Admin sections" className={pillGroupClass}>
          {TABS.map((tab) => (
            <AdminTab key={tab.to} {...tab} />
          ))}
        </nav>
      </PageHeader>
      <Outlet />
    </Page>
  );
}
