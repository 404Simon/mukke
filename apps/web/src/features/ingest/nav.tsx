import { Download } from "lucide-react";
import type { NavItem } from "../../shell/extension";
import { cn } from "../../ui/utils";
import { useActiveJobCount } from "./store";

export const DOWNLOADS_NAV_ID = "ingest.downloads";

function DownloadsIcon({ className }: { className?: string }) {
  const active = useActiveJobCount();
  return (
    <span className={cn("relative inline-flex shrink-0", className)}>
      <Download className="size-full" />
      {active > 0 && (
        <span
          aria-hidden="true"
          data-testid="downloads-badge"
          className="absolute -top-1.5 -right-2 grid h-4 min-w-4 place-items-center rounded-full bg-primary px-1 text-[10px] leading-none font-semibold text-primary-foreground tabular"
        >
          {active > 99 ? "99+" : active}
        </span>
      )}
    </span>
  );
}

export const downloadsNav: NavItem = {
  id: DOWNLOADS_NAV_ID,
  label: "Downloads",
  to: "/downloads",
  icon: DownloadsIcon,
  order: -900,
};
