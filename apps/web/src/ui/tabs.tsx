import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const Tabs = BaseTabs.Root;

export function TabsList({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.List>) {
  return (
    <BaseTabs.List
      data-slot="tabs-list"
      className={cn(
        "inline-flex h-[calc(var(--control-h)+8px)] items-center justify-center gap-1 rounded-[var(--control-radius)] bg-muted p-1 text-muted-foreground",
        className,
      )}
      {...props}
    />
  );
}

export function TabsTab({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.Tab>) {
  return (
    <BaseTabs.Tab
      data-slot="tabs-tab"
      className={cn(
        "inline-flex h-(--control-h) cursor-pointer items-center justify-center rounded-[var(--radius-sm)] px-3 text-sm font-medium whitespace-nowrap hover:text-foreground data-[active]:bg-background data-[active]:text-foreground data-[active]:shadow-xs disabled:pointer-events-none disabled:opacity-64",
        className,
      )}
      {...props}
    />
  );
}

export function TabsPanel({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.Panel>) {
  return <BaseTabs.Panel data-slot="tabs-panel" className={cn("outline-none", className)} {...props} />;
}
