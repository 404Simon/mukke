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
        "h-(--control-h) w-full min-w-0 rounded-full border border-transparent bg-foreground/8 px-4 text-base text-foreground placeholder:text-muted-foreground hover:bg-foreground/11 focus-visible:-outline-offset-2 disabled:cursor-not-allowed disabled:opacity-64 sm:text-sm",
        className,
      )}
      {...props}
    />
  );
}
