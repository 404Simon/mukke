import { useRouter } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Disc3, Download, Play, RotateCcw, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { player } from "../../audio";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import {
  clampProgress,
  splitJobs,
  stageLabel,
  STATUS_LABELS,
} from "./helpers";
import { useIngest } from "./store";
import type { IngestJob, IngestJobItem, IngestStatus } from "./types";

const STATUS_CLASS: Record<IngestStatus, string> = {
  queued: "bg-muted text-muted-foreground",
  running: "bg-primary/15 text-primary",
  done: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-400",
  failed: "bg-red-500/15 text-red-700 dark:text-red-400",
  duplicate: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
  cancelled: "bg-muted text-muted-foreground",
};

function StatusBadge({ status }: { status: IngestStatus }) {
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center rounded-full px-2 py-0.5 text-[11px] font-medium",
        STATUS_CLASS[status],
      )}
    >
      {STATUS_LABELS[status]}
    </span>
  );
}

function DuplicateItem({ item }: { item: IngestJobItem }) {
  const router = useRouter();
  const existing = useTrack(item.duplicateOf ?? "");
  const albumId = existing?.albumId ?? null;
  return (
    <li
      data-testid="duplicate-item"
      className="flex min-w-0 items-center gap-2 text-xs text-muted-foreground"
    >
      <span className="min-w-0 truncate text-foreground">{item.title}</span>
      <span className="shrink-0">is already in the library</span>
      {albumId === null ? (
        <span className="shrink-0">·</span>
      ) : (
        <a
          data-testid="duplicate-link"
          href={`/albums/${albumId}`}
          className="shrink-0 font-medium text-primary underline-offset-2 hover:underline"
          onClick={(event) => {
            event.preventDefault();
            router.history.push(`/albums/${albumId}`);
          }}
        >
          {existing?.title ?? "Open track"}
        </a>
      )}
    </li>
  );
}

function DoneActions({ job }: { job: IngestJob }) {
  const router = useRouter();
  const trackIds: string[] = [];
  for (const item of job.items) {
    if (typeof item.trackId === "string" && item.trackId.length > 0) trackIds.push(item.trackId);
  }
  const first = useTrack(trackIds[0] ?? "");
  if (trackIds.length === 0) return null;
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        aria-label={`Play ${job.title}`}
        onClick={() => {
          player.setShuffle(false);
          player.playQueue(trackIds, 0, job.title);
        }}
      >
        <Play className="size-3.5" />
        Play
      </Button>
      <Button
        size="sm"
        variant="ghost"
        aria-label={`Go to album for ${job.title}`}
        disabled={first === undefined}
        onClick={() => {
          if (first !== undefined) router.history.push(`/albums/${first.albumId}`);
        }}
      >
        <Disc3 className="size-3.5" />
        Go to album
      </Button>
    </>
  );
}

function JobCard({ job }: { job: IngestJob }) {
  const retryJob = useIngest((state) => state.retryJob);
  const downloadAnyway = useIngest((state) => state.downloadAnyway);
  const dismissJob = useIngest((state) => state.dismissJob);
  const [busy, setBusy] = useState(false);
  const active = job.status === "queued" || job.status === "running";
  const progress = clampProgress(job.progress);
  const percent = Math.round(progress * 100);
  const duplicates = job.items.filter(
    (item) => item.status === "duplicate" || item.duplicateOf !== null,
  );
  const retryable = job.status === "failed" || job.status === "cancelled";
  const failure =
    job.error ??
    job.items.find((item) => item.error !== null && item.error !== undefined)?.error ??
    null;

  async function runRetry() {
    if (busy) return;
    setBusy(true);
    await retryJob(job.id);
    setBusy(false);
  }

  async function runDownloadAnyway() {
    if (busy) return;
    setBusy(true);
    await downloadAnyway(job);
    setBusy(false);
  }

  return (
    <div
      data-testid="ingest-job"
      data-job-id={job.id}
      data-status={job.status}
      className="rounded-[var(--radius-md)] border border-border bg-card p-3 shadow-xs"
    >
      <div className="flex flex-wrap items-start gap-2">
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-2">
            <p className="truncate text-sm font-medium">{job.title}</p>
            <StatusBadge status={job.status} />
          </div>
          {active && (
            <div className="mt-2 flex items-center gap-2">
              <span className="shrink-0 text-xs text-muted-foreground">
                {stageLabel(job.stage)}
              </span>
              <div
                role="progressbar"
                aria-label={`${job.title} progress`}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={percent}
                className="h-1.5 min-w-16 flex-1 overflow-hidden rounded-full bg-muted"
              >
                <div
                  className="h-full origin-left bg-primary transition-transform duration-200"
                  style={{ transform: `scaleX(${progress})` }}
                />
              </div>
              <span className="w-9 shrink-0 text-right text-xs text-muted-foreground tabular">
                {percent}%
              </span>
            </div>
          )}
          {failure !== null && failure.length > 0 && (
            <p role="alert" className="mt-1.5 text-xs text-red-600 dark:text-red-400">
              {failure}
            </p>
          )}
          {duplicates.length > 0 && (
            <ul className="mt-1.5 flex flex-col gap-1">
              {duplicates.map((item) => (
                <DuplicateItem key={item.id} item={item} />
              ))}
            </ul>
          )}
        </div>
        <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">
          {retryable && (
            <Button
              size="sm"
              variant="outline"
              aria-label={`Retry ${job.title}`}
              disabled={busy}
              onClick={() => void runRetry()}
            >
              {busy ? <Spinner /> : <RotateCcw className="size-3.5" />}
              Retry
            </Button>
          )}
          {job.status === "duplicate" && (
            <Button
              size="sm"
              aria-label={`Download ${job.title} anyway`}
              disabled={busy}
              onClick={() => void runDownloadAnyway()}
            >
              {busy ? <Spinner /> : <Download className="size-3.5" />}
              Download anyway
            </Button>
          )}
          {job.status === "done" && <DoneActions job={job} />}
          {!active && (
            <Button
              size="icon"
              variant="ghost"
              aria-label={`Dismiss ${job.title}`}
              title="Dismiss"
              className="text-muted-foreground"
              onClick={() => void dismissJob(job.id)}
            >
              <X className="size-4" />
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

type JobRow =
  | { type: "header"; key: string; label: string }
  | { type: "job"; key: string; job: IngestJob };

export function JobsPanel() {
  const jobs = useIngest((state) => state.jobs);
  const loaded = useIngest((state) => state.loaded);
  const loading = useIngest((state) => state.loading);
  const nextCursor = useIngest((state) => state.nextCursor);
  const loadJobs = useIngest((state) => state.loadJobs);
  const loadMoreJobs = useIngest((state) => state.loadMoreJobs);
  const clearFinished = useIngest((state) => state.clearFinished);
  const parentRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!loaded && !loading) void loadJobs(true);
  }, [loaded, loading, loadJobs]);

  const [settled, setSettled] = useState(false);
  useEffect(() => {
    if (!loaded) return;
    const frame = requestAnimationFrame(() => setSettled(true));
    return () => cancelAnimationFrame(frame);
  }, [loaded]);

  const rows = useMemo<JobRow[]>(() => {
    const { active, finished } = splitJobs(jobs);
    const result: JobRow[] = [];
    if (active.length > 0) {
      result.push({ type: "header", key: "header-running", label: "Running" });
      for (const job of active) result.push({ type: "job", key: job.id, job });
    }
    if (finished.length > 0) {
      result.push({ type: "header", key: "header-finished", label: "Finished" });
      for (const job of finished) result.push({ type: "job", key: job.id, job });
    }
    return result;
  }, [jobs]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "header" ? 32 : 112),
    getItemKey: (index) => rows[index]?.key ?? index,
    overscan: 12,
    useFlushSync: false,
  });
  const virtualItems = virtualizer.getVirtualItems();
  const lastIndex = virtualItems.at(-1)?.index ?? -1;

  useEffect(() => {
    if (nextCursor === null || loading || rows.length === 0) return;
    if (lastIndex >= rows.length - 4) void loadMoreJobs();
  }, [lastIndex, rows.length, nextCursor, loading, loadMoreJobs]);

  if (!loaded && jobs.length === 0) {
    return (
      <div className="grid min-h-40 flex-1 place-items-center">
        {loading ? <Spinner /> : null}
      </div>
    );
  }

  if (jobs.length === 0) {
    return (
      <div className="p-4 sm:p-6">
        <EmptyState
          icon={<Download className="size-5" />}
          title="No downloads yet"
          description="Search YouTube Music, paste a URL or upload audio files to get started."
        />
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <h2 className="shrink-0 px-4 pt-3 pb-1 text-xs font-medium uppercase tracking-wide text-muted-foreground sm:px-6">
        Jobs
      </h2>
      <div
        ref={parentRef}
        data-testid="jobs-list"
        className="min-h-0 flex-1 overflow-auto pb-4"
      >
        <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
          {virtualItems.map((virtualRow) => {
            const row = rows[virtualRow.index];
            if (row === undefined) return null;
            return (
              <div
                key={row.key}
                data-index={virtualRow.index}
                ref={virtualizer.measureElement}
                className={cn(
                  "absolute top-0 left-0 w-full px-4 sm:px-6",
                  settled && "transition-transform duration-300 ease-out",
                )}
                style={{ transform: `translateY(${virtualRow.start}px)` }}
              >
                {row.type === "header" ? (
                  <div className="flex h-8 items-center justify-between text-xs font-medium uppercase tracking-wide text-muted-foreground">
                    {row.label}
                    {row.key === "header-finished" && (
                      <Button
                        size="sm"
                        variant="ghost"
                        className="normal-case tracking-normal"
                        onClick={() => void clearFinished()}
                      >
                        Clear finished
                      </Button>
                    )}
                  </div>
                ) : (
                  <div className="pb-2">
                    <JobCard job={row.job} />
                  </div>
                )}
              </div>
            );
          })}
        </div>
        {loading && jobs.length > 0 && (
          <div className="grid h-10 place-items-center">
            <Spinner />
          </div>
        )}
      </div>
    </div>
  );
}
