import { Headphones, Heart, Plus } from "lucide-react";
import { cn } from "../../ui/utils";
import { formatBytes } from "../ingest/helpers";
import type { ActivityPeriod, SongTotal } from "./api-types";
import { formatPeriod } from "./format";

const COLUMNS = [
  { key: "liked", label: "Liked", icon: Heart },
  { key: "listened", label: "Listened", icon: Headphones },
  { key: "added", label: "Added", icon: Plus },
] as const;

function Total({ songs, bytes }: SongTotal) {
  return (
    <span className="flex flex-col items-end sm:flex-row sm:items-baseline sm:justify-end">
      <span className={cn("poster text-2xl", songs === 0 && "text-muted-foreground")}>
        {songs.toLocaleString()}
      </span>
      <span className="text-xs text-muted-foreground sm:w-18">({formatBytes(bytes)})</span>
    </span>
  );
}

export function ActivityTable({ label, activity }: { label: string; activity: ActivityPeriod[] }) {
  return (
    <table aria-label={label} className="w-full table-fixed tabular">
      <thead>
        <tr className="h-8 text-sm text-muted-foreground">
          <th scope="col" className="w-1/5 text-left font-medium">
            <span className="sr-only">Period</span>
          </th>
          {COLUMNS.map(({ key, label: name, icon: Icon }) => (
            <th key={key} scope="col" className="font-medium">
              <span className="flex items-center justify-end gap-1.5">
                <Icon aria-hidden="true" className="size-3.5 text-tint" />
                {name}
              </span>
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {activity.map((period) => (
          <tr key={period.days} className="h-13 border-t border-foreground/8 sm:h-9">
            <th scope="row" className="text-left text-sm font-medium whitespace-nowrap">
              {formatPeriod(period.days)}
            </th>
            {COLUMNS.map(({ key }) => (
              <td key={key} className="text-right whitespace-nowrap">
                <Total {...period[key]} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
