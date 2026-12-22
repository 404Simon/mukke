import { Menu as MenuPrimitive } from "@base-ui/react/menu";
import { useRouter } from "@tanstack/react-router";
import { Keyboard, LogOut, Monitor, Moon, Settings, ShieldCheck, Sun } from "lucide-react";
import type { ReactElement } from "react";
import { logout, useSession } from "../data/session";
import { Menu, MenuContent, MenuItem, MenuLabel, MenuSeparator, MenuTrigger } from "../ui/menu";
import { cn } from "../ui/utils";
import { useMediaQuery } from "./media";
import { useTheme, type ThemeMode } from "./theme";
import { useShellUi } from "./ui-state";

const THEMES: { mode: ThemeMode; label: string; icon: typeof Sun }[] = [
  { mode: "light", label: "Light", icon: Sun },
  { mode: "dark", label: "Dark", icon: Moon },
  { mode: "system", label: "System", icon: Monitor },
];

function Avatar({ name }: { name: string }) {
  return (
    <span
      aria-hidden="true"
      className="poster grid size-8 shrink-0 place-items-center rounded-full bg-primary pt-0.5 text-xl text-primary-foreground uppercase"
    >
      {name.slice(0, 1)}
    </span>
  );
}

function AccountMenu({ trigger, side }: { trigger: ReactElement; side: "top" | "bottom" }) {
  const router = useRouter();
  const user = useSession((state) => state.user);
  const mode = useTheme((state) => state.mode);
  const setMode = useTheme((state) => state.setMode);
  const setHelpOpen = useShellUi((state) => state.setHelpOpen);
  const showShortcuts = useMediaQuery("(hover: hover) and (pointer: fine)");
  return (
    <Menu>
      <MenuTrigger render={trigger} />
      <MenuContent align={side === "top" ? "start" : "end"} side={side} className="w-60">
        <MenuLabel>
          <span className="text-sm font-semibold text-foreground">{user?.username ?? "Account"}</span>
          {user !== null && <span className="ml-1.5 capitalize">{user.role}</span>}
        </MenuLabel>
        <MenuPrimitive.RadioGroup
          aria-label="Theme"
          value={mode}
          onValueChange={(value: ThemeMode) => setMode(value)}
          className="my-1 grid grid-cols-3 gap-1 rounded-md bg-foreground/8 p-1"
        >
          {THEMES.map(({ mode: value, label, icon: Icon }) => (
            <MenuPrimitive.RadioItem
              key={value}
              value={value}
              closeOnClick
              className="flex cursor-pointer flex-col items-center gap-1 rounded-sm py-2 text-xs font-medium outline-none data-[checked]:bg-background data-[highlighted]:bg-foreground/10"
            >
              <Icon className="size-4" />
              {label}
            </MenuPrimitive.RadioItem>
          ))}
        </MenuPrimitive.RadioGroup>
        <MenuItem data-testid="nav-settings" onClick={() => router.history.push("/settings")}>
          <Settings className="size-(--icon)" />
          Settings
        </MenuItem>
        {user?.role === "admin" && (
          <MenuItem data-testid="nav-admin" onClick={() => router.history.push("/admin/users")}>
            <ShieldCheck className="size-(--icon)" />
            Admin
          </MenuItem>
        )}
        {showShortcuts && (
          <MenuItem onClick={() => setHelpOpen(true)}>
            <Keyboard className="size-(--icon)" />
            Keyboard shortcuts
          </MenuItem>
        )}
        <MenuSeparator />
        <MenuItem onClick={() => void logout()}>
          <LogOut className="size-(--icon)" />
          Log out
        </MenuItem>
      </MenuContent>
    </Menu>
  );
}

export function AccountButton({ variant }: { variant: "row" | "icon" }) {
  const name = useSession((state) => state.user?.username ?? "Account");
  return (
    <AccountMenu
      side={variant === "row" ? "top" : "bottom"}
      trigger={
        <button
          type="button"
          aria-label="Account menu"
          data-testid="account-menu-trigger"
          className={cn(
            "pointer-events-auto flex cursor-pointer items-center gap-2.5 rounded-full hover:bg-foreground/8",
            variant === "row" ? "w-full p-1.5 text-left" : "p-1",
          )}
        >
          <Avatar name={name} />
          {variant === "row" && <span className="truncate text-sm font-semibold">{name}</span>}
        </button>
      }
    />
  );
}
