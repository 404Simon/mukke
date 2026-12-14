import { Check, X } from "lucide-react";
import { Button } from "../../ui/button";
import { formatBytes } from "./helpers";
import { useIngest } from "./store";

export function UploadList() {
  const uploads = useIngest((state) => state.uploads);
  const dismissUpload = useIngest((state) => state.dismissUpload);
  if (uploads.length === 0) return null;
  return (
    <section aria-label="Uploads" data-testid="upload-list" className="mt-3 flex flex-col gap-2">
      {uploads.map((entry) => {
        const percent =
          entry.status === "done"
            ? 100
            : entry.size === 0
              ? 0
              : Math.min(100, Math.round((entry.loaded / entry.size) * 100));
        return (
          <div
            key={entry.id}
            data-testid="upload-item"
            data-status={entry.status}
            className="rounded-[var(--radius-md)] border border-border bg-card px-3 py-2 shadow-xs"
          >
            <div className="flex items-center gap-2">
              <span className="min-w-0 flex-1 truncate text-sm font-medium">{entry.name}</span>
              <span className="shrink-0 text-xs text-muted-foreground tabular">
                {entry.status === "error"
                  ? "Failed"
                  : entry.status === "done"
                    ? "Uploaded"
                    : `${percent}%`}
              </span>
              {entry.status === "done" ? (
                <Check className="size-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
              ) : entry.status === "error" ? (
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-6 text-muted-foreground pointer-coarse:size-9"
                  aria-label={`Dismiss ${entry.name}`}
                  onClick={() => dismissUpload(entry.id)}
                >
                  <X className="size-3.5" />
                </Button>
              ) : null}
            </div>
            <div
              role="progressbar"
              aria-label={`Upload ${entry.name}`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={percent}
              className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-muted"
            >
              <div
                className="h-full origin-left bg-primary transition-transform duration-200"
                style={{ transform: `scaleX(${percent / 100})` }}
              />
            </div>
            <p className="mt-1 text-[11px] text-muted-foreground tabular">
              {formatBytes(entry.loaded)} / {formatBytes(entry.size)}
              {entry.error !== undefined ? ` · ${entry.error}` : ""}
            </p>
          </div>
        );
      })}
    </section>
  );
}
