import { Popover as BasePopover } from "@base-ui/react/popover";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const Popover = BasePopover.Root;
export const PopoverTrigger = BasePopover.Trigger;
export const PopoverClose = BasePopover.Close;

export function PopoverContent({
  className,
  side = "bottom",
  align = "start",
  ...props
}: ComponentPropsWithoutRef<typeof BasePopover.Popup> &
  Pick<ComponentPropsWithoutRef<typeof BasePopover.Positioner>, "side" | "align">) {
  return (
    <BasePopover.Portal>
      <BasePopover.Positioner side={side} align={align} sideOffset={4} className="z-50">
        <BasePopover.Popup
          data-slot="popover-content"
          className={cn(
            "glass max-w-[calc(100dvw-1rem)] rounded-[var(--radius-md)] border border-border bg-card p-3 text-card-foreground shadow-md outline-none",
            className,
          )}
          {...props}
        />
      </BasePopover.Positioner>
    </BasePopover.Portal>
  );
}

export function PopoverTitle({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BasePopover.Title>) {
  return (
    <BasePopover.Title
      data-slot="popover-title"
      className={cn("text-sm font-medium", className)}
      {...props}
    />
  );
}

export function PopoverDescription({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BasePopover.Description>) {
  return (
    <BasePopover.Description
      data-slot="popover-description"
      className={cn("text-sm text-muted-foreground", className)}
      {...props}
    />
  );
}
