import { useRouter } from "@tanstack/react-router";
import { KeyRound, Library, Settings, Users } from "lucide-react";
import { useEffect } from "react";
import { useSession } from "../../data/session";
import { registerCommand } from "../../shell/registry";

export function SettingsCommandHost() {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);

  useEffect(() => {
    if (role === undefined) return;
    const disposers = [
      registerCommand({
        id: "settings.open",
        title: "Open settings",
        section: "Navigation",
        keywords: ["preferences", "theme", "password", "devices", "account", "audio"],
        icon: Settings,
        run: () => router.history.push("/settings"),
      }),
    ];
    if (role === "admin") {
      disposers.push(
        registerCommand({
          id: "admin.users",
          title: "Manage users",
          section: "Admin",
          keywords: ["accounts", "roles", "passwords"],
          icon: Users,
          run: () => router.history.push("/admin/users"),
        }),
        registerCommand({
          id: "admin.guest-pins",
          title: "Manage guest PINs",
          section: "Admin",
          keywords: ["guests", "pin", "invite", "qr"],
          icon: KeyRound,
          run: () => router.history.push("/admin/guest-pins"),
        }),
        registerCommand({
          id: "admin.library",
          title: "Library scan",
          section: "Admin",
          keywords: ["rescan", "scanner", "errors", "index"],
          icon: Library,
          run: () => router.history.push("/admin/library"),
        }),
      );
    }
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [role, router]);

  return null;
}
