import { Tooltip as BaseTooltip } from "@base-ui/react/tooltip";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const TooltipProvider = BaseTooltip.Provider;
export const Tooltip = BaseTooltip.Root;
export const TooltipTrigger = BaseTooltip.Trigger;

export function TooltipContent({
  className,
  side = "top",
  align = "center",
  ...props
}: ComponentPropsWithoutRef<typeof BaseTooltip.Popup> &
  Pick<ComponentPropsWithoutRef<typeof BaseTooltip.Positioner>, "side" | "align">) {
  return (
    <BaseTooltip.Portal>
      <BaseTooltip.Positioner side={side} align={align} sideOffset={6} className="z-50">
        <BaseTooltip.Popup
          data-slot="tooltip-content"
          className={cn(
            "rounded-[var(--radius-md)] border border-border bg-card px-2.5 py-1.5 text-xs text-card-foreground shadow-md outline-none",
            className,
          )}
          {...props}
        />
      </BaseTooltip.Positioner>
    </BaseTooltip.Portal>
  );
}
