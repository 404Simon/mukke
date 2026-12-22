import { useRouter } from "@tanstack/react-router";
import { CirclePlus, Disc3, Download, Play, RotateCcw, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { player } from "../../audio";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { usePageVirtualizer } from "../../ui/page";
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
  queued: "text-muted-foreground",
  running: "text-tint",
  done: "text-success",
  failed: "text-danger",
  duplicate: "text-warning",
  cancelled: "text-muted-foreground",
};

function DuplicateItem({ item }: { item: IngestJobItem }) {
  const router = useRouter();
  const existing = useTrack(item.duplicateOf ?? "");
  const albumId = existing?.albumId ?? null;
  return (
    <li data-testid="duplicate-item" className="text-sm text-foreground/80">
      {item.title} is already in the library
      {albumId !== null && (
        <>
          {" as "}
          <a
            data-testid="duplicate-link"
            href={`/albums/${albumId}`}
            className="font-medium text-tint hover:underline"
            onClick={(event) => {
              event.preventDefault();
              router.history.push(`/albums/${albumId}`);
            }}
          >
            {existing?.title ?? "this track"}
          </a>
        </>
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
        <Play className="fill-current" />
        Play
      </Button>
      <Button
        size="sm"
        variant="outline"
        aria-label={`Go to album for ${job.title}`}
        disabled={first === undefined}
        onClick={() => {
          if (first !== undefined) router.history.push(`/albums/${first.albumId}`);
        }}
      >
        <Disc3 />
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
      className="rounded-lg bg-foreground/6 p-3.5"
    >
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          <p className="truncate font-semibold">{job.title}</p>
          <p className={cn("text-sm font-medium", STATUS_CLASS[job.status])}>
            {job.status === "running" ? stageLabel(job.stage) : STATUS_LABELS[job.status]}
          </p>
        </div>
        {active ? (
          <span className="text-sm text-muted-foreground tabular">{percent}%</span>
        ) : (
          <Button
            size="icon"
            variant="ghost"
            aria-label={`Dismiss ${job.title}`}
            title="Dismiss"
            className="-mt-1 -mr-1.5 text-muted-foreground"
            onClick={() => void dismissJob(job.id)}
          >
            <X />
          </Button>
        )}
      </div>
      {active && (
        <div
          role="progressbar"
          aria-label={`${job.title} progress`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
          className="mt-2.5 h-1.5 overflow-hidden rounded-full bg-foreground/15"
        >
          <div
            className="h-full origin-left bg-tint transition-transform duration-200"
            style={{ transform: `scaleX(${progress})` }}
          />
        </div>
      )}
      {failure !== null && failure.length > 0 && (
        <p role="alert" className="mt-1 text-sm text-foreground/80">
          {failure}
        </p>
      )}
      {duplicates.length > 0 && (
        <ul className="mt-1 flex flex-col gap-1">
          {duplicates.map((item) => (
            <DuplicateItem key={item.id} item={item} />
          ))}
        </ul>
      )}
      {!active && (
        <div className="mt-2.5 flex flex-wrap gap-2 empty:hidden">
          {retryable && (
            <Button
              size="sm"
              variant="outline"
              aria-label={`Retry ${job.title}`}
              disabled={busy}
              onClick={() => void runRetry()}
            >
              {busy ? <Spinner /> : <RotateCcw />}
              Retry
            </Button>
          )}
          {job.status === "duplicate" && (
            <Button
              size="sm"
              variant="outline"
              aria-label={`Download ${job.title} anyway`}
              disabled={busy}
              onClick={() => void runDownloadAnyway()}
            >
              {busy ? <Spinner /> : <Download />}
              Download anyway
            </Button>
          )}
          {job.status === "done" && <DoneActions job={job} />}
        </div>
      )}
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

  const { containerRef, virtualizer, scrollMargin } = usePageVirtualizer({
    count: rows.length,
    estimateSize: (index) => (rows[index]?.type === "header" ? 52 : 112),
    getItemKey: (index) => rows[index]?.key ?? index,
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
      <EmptyState
        icon={<CirclePlus />}
        title="No downloads yet"
        description="Search, paste a link or drop audio files here. They arrive tagged, with cover and lyrics."
      />
    );
  }

  return (
    <>
      <div
        ref={containerRef}
        data-testid="jobs-list"
        className="relative"
        style={{ height: virtualizer.getTotalSize() }}
      >
        {virtualItems.map((virtualRow) => {
          const row = rows[virtualRow.index];
          if (row === undefined) return null;
          return (
            <div
              key={row.key}
              data-index={virtualRow.index}
              ref={virtualizer.measureElement}
              className={cn(
                "absolute inset-x-0 top-0",
                settled && "transition-transform duration-300 ease-(--ease-out)",
              )}
              style={{ transform: `translateY(${virtualRow.start - scrollMargin}px)` }}
            >
              {row.type === "header" ? (
                <div className="flex h-13 items-center justify-between">
                  <h2 className="poster pt-1 text-3xl">{row.label}</h2>
                  {row.key === "header-finished" && (
                    <Button size="sm" variant="ghost" onClick={() => void clearFinished()}>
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
      {loading && (
        <div className="grid h-12 place-items-center">
          <Spinner />
        </div>
      )}
    </>
  );
}
