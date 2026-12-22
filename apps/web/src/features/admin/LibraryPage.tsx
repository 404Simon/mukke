import { AlertTriangle, Play, RefreshCw, RotateCcw, ScanLine } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, unwrap } from "../../api/client";
import { on } from "../../data/ws";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { toast } from "../../ui/toast";
import { formatDateTime } from "./admin-utils";
import type { ScanError, ScanStatus } from "./admin-types";
import { VirtualList } from "../../ui/virtual-list";

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : "Please try again.";
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg bg-foreground/6 p-4">
      <p className="text-sm text-muted-foreground">{label}</p>
      <p className="poster mt-1 pt-1 text-3xl tabular">{value}</p>
    </div>
  );
}

export function LibraryPage() {
  const [status, setStatus] = useState<ScanStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const next = await unwrap(api.GET("/api/v1/admin/scan"));
      setStatus(next);
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  useEffect(() => {
    void load();
    const off = on("scan", (frame) => {
      setStatus(frame.status);
      setError(null);
    });
    return off;
  }, [load]);

  async function startScan(full: boolean) {
    setBusy(true);
    try {
      const next = await unwrap(
        api.POST("/api/v1/admin/scan", { body: { full } }),
      );
      setStatus(next);
      toast({ title: full ? "Full rescan started" : "Rescan started" });
    } catch (cause) {
      toast({ title: "Couldn't start scan", description: errorMessage(cause) });
    } finally {
      setBusy(false);
    }
  }

  if (error !== null && status === null) {
    return (
      <div className="p-4 sm:p-6">
        <EmptyState
          icon={<AlertTriangle />}
          title="Couldn't load scan status"
          description={error}
          action={
            <Button variant="outline" onClick={() => void load()}>
              Retry
            </Button>
          }
        />
      </div>
    );
  }

  if (status === null) {
    return (
      <div className="grid h-40 place-items-center">
        <Spinner />
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-5 px-4 @2xl:px-7">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 poster pt-1 text-3xl">
            Library scan
            <span
              className={
                status.running
                  ? "inline-flex items-center gap-1.5 rounded-full bg-primary px-2.5 py-1 font-sans text-xs font-semibold text-primary-foreground"
                  : "inline-flex items-center gap-1.5 rounded-full bg-foreground/10 px-2.5 py-1 font-sans text-xs font-semibold"
              }
            >
              {status.running && <Spinner className="size-3" />}
              {status.running ? "Running" : "Idle"}
            </span>
          </h2>
          <p className="mt-0.5 text-sm text-muted-foreground">
            Scan the music folder for new or changed files.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="icon" aria-label="Refresh scan status" title="Refresh" onClick={() => void load()}>
            <RefreshCw />
          </Button>
          <Button variant="outline" disabled={busy} onClick={() => void startScan(false)}>
            <Play />
            Rescan
          </Button>
          <Button disabled={busy} onClick={() => void startScan(true)}>
            <RotateCcw />
            Full rescan
          </Button>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Stat label="Files seen" value={status.filesSeen.toLocaleString()} />
        <Stat label="Files changed" value={status.filesChanged.toLocaleString()} />
        <Stat label="Started" value={formatDateTime(status.startedAt)} />
        <Stat
          label="Finished"
          value={status.running ? "In progress" : formatDateTime(status.finishedAt)}
        />
      </div>

      <section className="flex flex-col gap-3">
        <h3 className="poster pt-1 text-2xl">
          Scan errors
          {status.errors.length > 0 && (
            <span className="ml-2 text-xs font-normal text-muted-foreground tabular">
              {status.errors.length}
            </span>
          )}
        </h3>
        {status.errors.length === 0 ? (
          <EmptyState
            icon={<ScanLine />}
            title="No scan errors"
            description="Problems found while scanning files appear here."
          />
        ) : (
          <div>
            <VirtualList
                items={status.errors}
              rowHeight={56}
              getKey={(item, index) => `${item.path}-${index}`}
              renderItem={(item: ScanError) => (
                <div
                  data-testid="scan-error-row"
                  className="flex min-h-14 flex-col justify-center  py-1.5 "
                >
                  <p className="break-all whitespace-normal font-mono text-xs text-foreground">
                    {item.path.length > 0 ? item.path : "(scan)"}
                  </p>
                  <p className="break-all whitespace-normal text-xs text-danger">
                    {item.message}
                  </p>
                </div>
              )}
            />
          </div>
        )}
      </section>
    </div>
  );
}
