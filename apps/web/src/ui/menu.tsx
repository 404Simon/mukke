import { Menu as BaseMenu } from "@base-ui/react/menu";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const Menu = BaseMenu.Root;
export const MenuTrigger = BaseMenu.Trigger;
export const MenuGroup = BaseMenu.Group;
export const MenuSubmenu = BaseMenu.SubmenuRoot;
export const MenuSubmenuTrigger = BaseMenu.SubmenuTrigger;

export function MenuLabel({
  className,
  ...props
}: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      data-slot="menu-label"
      className={cn("px-2 py-1.5 text-xs font-medium text-muted-foreground", className)}
      {...props}
    />
  );
}

export function MenuContent({
  className,
  side = "bottom",
  align = "start",
  ...props
}: ComponentPropsWithoutRef<typeof BaseMenu.Popup> &
  Pick<ComponentPropsWithoutRef<typeof BaseMenu.Positioner>, "side" | "align">) {
  return (
    <BaseMenu.Portal>
      <BaseMenu.Positioner side={side} align={align} sideOffset={4} className="z-50">
        <BaseMenu.Popup
          data-slot="menu-content"
          className={cn(
            "glass max-w-[calc(100dvw-1rem)] min-w-44 rounded-[var(--radius-md)] border border-border bg-card p-1 text-card-foreground shadow-md outline-none",
            className,
          )}
          {...props}
        />
      </BaseMenu.Positioner>
    </BaseMenu.Portal>
  );
}

export function MenuItem({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseMenu.Item>) {
  return (
    <BaseMenu.Item
      data-slot="menu-item"
      className={cn(
        "relative flex min-h-(--control-h) cursor-pointer select-none items-center gap-2 rounded-[var(--radius-sm)] px-2 text-sm outline-none data-[highlighted]:bg-accent data-[highlighted]:text-accent-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-64",
        className,
      )}
      {...props}
    />
  );
}

export function MenuGroupLabel(props: ComponentPropsWithoutRef<typeof BaseMenu.GroupLabel>) {
  return <BaseMenu.GroupLabel data-slot="menu-group-label" {...props} />;
}

export function MenuSeparator({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseMenu.Separator>) {
  return (
    <BaseMenu.Separator
      data-slot="menu-separator"
      className={cn("-mx-1 my-1 h-px bg-border", className)}
      {...props}
    />
  );
}
