import { Switch as BaseSwitch } from "@base-ui/react/switch";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export function Switch({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseSwitch.Root>) {
  return (
    <BaseSwitch.Root
      data-slot="switch"
      className={cn(
        "relative inline-flex h-[calc(var(--control-h)*0.6)] w-[calc(var(--control-h)*1.1)] shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground/35 transition-colors after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:size-full after:content-[''] data-[checked]:bg-primary disabled:cursor-not-allowed disabled:opacity-64",
        className,
      )}
      {...props}
    >
      <BaseSwitch.Thumb
        data-slot="switch-thumb"
        className="block size-[calc(var(--control-h)*0.6-4px)] shrink-0 translate-x-0.5 rounded-full bg-background shadow-xs transition-transform data-[checked]:translate-x-[calc(var(--control-h)*0.5)]"
      />
    </BaseSwitch.Root>
  );
}
