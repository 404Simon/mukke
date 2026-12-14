import { Input as BaseInput } from "@base-ui/react/input";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export function Input({
  className,
  type = "text",
  ...props
}: ComponentPropsWithoutRef<typeof BaseInput>) {
  return (
    <BaseInput
      data-slot="input"
      type={type}
      className={cn(
        "h-8 w-full min-w-0 rounded-[var(--control-radius)] border border-border bg-background px-3 text-sm text-foreground shadow-xs outline-none transition-[border-color,box-shadow] placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30 disabled:cursor-not-allowed disabled:opacity-64 pointer-coarse:h-9",
        className,
      )}
      {...props}
    />
  );
}
