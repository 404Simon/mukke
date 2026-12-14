import { ScrollArea as BaseScrollArea } from "@base-ui/react/scroll-area";
import type { ComponentPropsWithoutRef, ReactNode } from "react";
import { cn } from "./utils";

export interface ScrollAreaProps extends ComponentPropsWithoutRef<typeof BaseScrollArea.Root> {
  viewportClassName?: string;
  children?: ReactNode;
}

export function ScrollArea({ className, viewportClassName, children, ...props }: ScrollAreaProps) {
  return (
    <BaseScrollArea.Root
      data-slot="scroll-area"
      className={cn("relative overflow-hidden", className)}
      {...props}
    >
      <BaseScrollArea.Viewport
        data-slot="scroll-area-viewport"
        className={cn("size-full overflow-auto outline-none", viewportClassName)}
      >
        {children}
      </BaseScrollArea.Viewport>
      <BaseScrollArea.Scrollbar
        data-slot="scroll-area-scrollbar"
        className="flex w-2 touch-none select-none p-0.5 data-[orientation=horizontal]:h-2 data-[orientation=vertical]:w-2"
      >
        <BaseScrollArea.Thumb
          data-slot="scroll-area-thumb"
          className="flex-1 rounded-full bg-border"
        />
      </BaseScrollArea.Scrollbar>
      <BaseScrollArea.Corner />
    </BaseScrollArea.Root>
  );
}
