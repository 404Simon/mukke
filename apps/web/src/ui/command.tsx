import { Search } from "lucide-react";
import type { ComponentPropsWithoutRef, ReactNode } from "react";
import { cn } from "./utils";

export function Command({ className, ...props }: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      data-slot="command"
      className={cn(
        "flex w-full flex-col overflow-hidden rounded-[var(--radius-lg)] border border-border bg-card text-card-foreground shadow-lg",
        className,
      )}
      {...props}
    />
  );
}

export function CommandInput({
  className,
  ...props
}: ComponentPropsWithoutRef<"input">) {
  return (
    <div
      data-slot="command-input-wrapper"
      className="flex h-[calc(var(--control-h)+8px)] items-center gap-2 border-b border-border px-3"
    >
      <Search className="size-4 shrink-0 text-muted-foreground" />
      <input
        data-slot="command-input"
        role="combobox"
        aria-expanded="true"
        autoComplete="off"
        className={cn(
          "h-full w-full bg-transparent text-base text-foreground outline-none placeholder:text-muted-foreground sm:text-sm",
          className,
        )}
        {...props}
      />
    </div>
  );
}

export function CommandList({
  className,
  ...props
}: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      data-slot="command-list"
      role="listbox"
      className={cn("max-h-80 overflow-y-auto overflow-x-hidden p-1", className)}
      {...props}
    />
  );
}

export function CommandEmpty({
  className,
  ...props
}: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      data-slot="command-empty"
      className={cn("py-6 text-center text-sm text-muted-foreground", className)}
      {...props}
    />
  );
}

export function CommandGroup({
  heading,
  className,
  children,
  ...props
}: ComponentPropsWithoutRef<"div"> & { heading?: string }) {
  return (
    <div data-slot="command-group" className={cn("py-1", className)} {...props}>
      {heading !== undefined && (
        <div className="px-2 py-1.5 text-xs font-medium text-muted-foreground">{heading}</div>
      )}
      {children}
    </div>
  );
}

export interface CommandItemProps extends Omit<ComponentPropsWithoutRef<"button">, "type"> {
  selected?: boolean;
  icon?: ReactNode;
  shortcut?: ReactNode;
}

export function CommandItem({
  className,
  selected = false,
  icon,
  shortcut,
  children,
  ...props
}: CommandItemProps) {
  return (
    <button
      data-slot="command-item"
      data-selected={selected ? "" : undefined}
      type="button"
      role="option"
      aria-selected={selected}
      className={cn(
        "flex h-(--control-h) w-full cursor-pointer items-center gap-2 rounded-[var(--radius-sm)] px-2 text-left text-sm outline-none hover:bg-accent data-[selected]:bg-accent data-[selected]:text-accent-foreground",
        className,
      )}
      {...props}
    >
      {icon !== undefined && <span className="shrink-0 text-muted-foreground">{icon}</span>}
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {shortcut !== undefined && (
        <span className="shrink-0 text-xs text-muted-foreground">{shortcut}</span>
      )}
    </button>
  );
}

export function CommandSeparator({
  className,
  ...props
}: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      data-slot="command-separator"
      className={cn("-mx-1 my-1 h-px bg-border", className)}
      {...props}
    />
  );
}

export function CommandShortcut({
  className,
  ...props
}: ComponentPropsWithoutRef<"span">) {
  return (
    <span
      data-slot="command-shortcut"
      className={cn("ml-auto text-xs text-muted-foreground", className)}
      {...props}
    />
  );
}
