import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export const Tabs = BaseTabs.Root;

export const pillGroupClass = "no-scrollbar flex max-w-full items-center gap-1.5 overflow-x-auto";

export const pillClass =
  "relative inline-flex h-(--control-h) shrink-0 cursor-pointer items-center gap-2 rounded-full bg-foreground/8 px-4 text-sm font-semibold whitespace-nowrap hover:bg-foreground/14 aria-pressed:bg-foreground aria-pressed:text-background aria-[current=page]:bg-foreground aria-[current=page]:text-background data-[active]:bg-foreground data-[active]:text-background disabled:pointer-events-none";

export function TabsList({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.List>) {
  return <BaseTabs.List data-slot="tabs-list" className={cn(pillGroupClass, className)} {...props} />;
}

export function TabsTab({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.Tab>) {
  return <BaseTabs.Tab data-slot="tabs-tab" className={cn(pillClass, className)} {...props} />;
}

export function TabsPanel({ className, ...props }: ComponentPropsWithoutRef<typeof BaseTabs.Panel>) {
  return <BaseTabs.Panel data-slot="tabs-panel" className={cn("-outline-offset-2", className)} {...props} />;
}
