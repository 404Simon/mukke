import type { IngestJob, IngestStage, IngestStatus } from "./types";

export function looksLikeUrl(value: string): boolean {
  const trimmed = value.trim();
  if (trimmed.length === 0 || /\s/.test(trimmed)) return false;
  return /^[a-z][a-z\d+.-]*:\/\//i.test(trimmed) || /^www\./i.test(trimmed);
}

export function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.round(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const STAGE_LABELS: Record<IngestStage, string> = {
  resolve: "Resolving",
  download: "Downloading",
  match: "Matching",
  tag: "Tagging",
  lyrics: "Fetching lyrics",
  replaygain: "ReplayGain",
  dedup: "Checking duplicates",
  import: "Importing",
};

export const STATUS_LABELS: Record<IngestStatus, string> = {
  queued: "Queued",
  running: "Running",
  done: "Done",
  failed: "Failed",
  duplicate: "Duplicate",
  cancelled: "Cancelled",
};

export function stageLabel(stage: IngestStage | null | undefined): string {
  return stage === null || stage === undefined ? "Queued" : STAGE_LABELS[stage];
}

export function isActiveJob(job: IngestJob): boolean {
  return job.status === "queued" || job.status === "running";
}

export function splitJobs(jobs: readonly IngestJob[]): {
  active: IngestJob[];
  finished: IngestJob[];
} {
  const active: IngestJob[] = [];
  const finished: IngestJob[] = [];
  for (const job of jobs) {
    if (isActiveJob(job)) active.push(job);
    else finished.push(job);
  }
  active.sort((a, b) => {
    if (a.status !== b.status) return a.status === "running" ? -1 : 1;
    return b.createdAt - a.createdAt;
  });
  finished.sort((a, b) => b.createdAt - a.createdAt);
  return { active, finished };
}

export function clampProgress(progress: number): number {
  if (!Number.isFinite(progress)) return 0;
  return Math.min(1, Math.max(0, progress));
}

export function perFileLoaded(sizes: readonly number[], loaded: number): number[] {
  let remaining = Math.max(0, loaded);
  return sizes.map((size) => {
    const value = Math.min(size, remaining);
    remaining -= value;
    return Math.max(0, value);
  });
}

export const ALLOWED_UPLOAD_EXTENSIONS = ["mp3", "opus", "ogg", "flac", "m4a"];

export function uploadExtension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot < 0 ? "" : name.slice(dot + 1).toLowerCase();
}

export function errorMessage(error: unknown, fallback = "Please try again."): string {
  return error instanceof Error && error.message.length > 0 ? error.message : fallback;
}

export function mergeJobs(existing: readonly IngestJob[], incoming: readonly IngestJob[]): IngestJob[] {
  const map = new Map<string, IngestJob>();
  for (const job of existing) map.set(job.id, job);
  for (const job of incoming) {
    const current = map.get(job.id);
    if (current === undefined || job.updatedAt >= current.updatedAt) map.set(job.id, job);
  }
  return [...map.values()];
}
