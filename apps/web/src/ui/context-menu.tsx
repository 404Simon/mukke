import { ContextMenu as BaseContextMenu } from "@base-ui/react/context-menu";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const ContextMenu = BaseContextMenu.Root;

export function ContextMenuTrigger({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseContextMenu.Trigger>) {
  return (
    <BaseContextMenu.Trigger
      data-slot="context-menu-trigger"
      className={cn("select-none [-webkit-touch-callout:none]", className)}
      {...props}
    />
  );
}

export function ContextMenuContent({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseContextMenu.Popup>) {
  return (
    <BaseContextMenu.Portal>
      <BaseContextMenu.Positioner className="z-50">
        <BaseContextMenu.Popup
          data-slot="context-menu-content"
          className={cn(
            "glass max-w-[calc(100dvw-1rem)] min-w-44 rounded-[var(--radius-md)] border border-border bg-card p-1 text-card-foreground shadow-md outline-none",
            className,
          )}
          {...props}
        />
      </BaseContextMenu.Positioner>
    </BaseContextMenu.Portal>
  );
}

export function ContextMenuItem({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseContextMenu.Item>) {
  return (
    <BaseContextMenu.Item
      data-slot="context-menu-item"
      className={cn(
        "relative flex min-h-(--control-h) cursor-pointer select-none items-center gap-2 rounded-[var(--radius-sm)] px-2 text-sm outline-none data-[highlighted]:bg-accent data-[highlighted]:text-accent-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-64",
        className,
      )}
      {...props}
    />
  );
}

export function ContextMenuSeparator({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseContextMenu.Separator>) {
  return (
    <BaseContextMenu.Separator
      data-slot="context-menu-separator"
      className={cn("-mx-1 my-1 h-px bg-border", className)}
      {...props}
    />
  );
}
