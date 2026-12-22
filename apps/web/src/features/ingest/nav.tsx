import { CirclePlus } from "lucide-react";
import type { NavItem } from "../../shell/extension";
import { cn } from "../../ui/utils";
import { useActiveJobCount } from "./store";

function DownloadsIcon({ className }: { className?: string }) {
  const active = useActiveJobCount();
  return (
    <span className={cn("relative inline-flex shrink-0", className)}>
      <CirclePlus className="size-full" />
      {active > 0 && (
        <span
          aria-hidden="true"
          data-testid="downloads-badge"
          className="absolute -top-1.5 -right-2 grid h-4 min-w-4 place-items-center rounded-full bg-like px-1 text-[10px] leading-none font-bold text-background tabular"
        >
          {active > 99 ? "99+" : active}
        </span>
      )}
    </span>
  );
}

export const downloadsNav: NavItem = {
  id: "ingest.downloads",
  label: "Add music",
  to: "/downloads",
  icon: DownloadsIcon,
  order: 30,
  group: "main",
  account: true,
};
