import { parseJson } from "../../api/json";
import { create } from "zustand";
import { api, unwrap } from "../../api/client";
import { toast } from "../../ui/toast";
import {
  ALLOWED_UPLOAD_EXTENSIONS,
  errorMessage,
  isActiveJob,
  mergeJobs,
  perFileLoaded,
  uploadExtension,
} from "./helpers";
import type { IngestJob, IngestKind, IngestSource } from "./types";

export interface UploadEntry {
  id: string;
  name: string;
  size: number;
  loaded: number;
  status: "uploading" | "done" | "error";
  error?: string;
}

interface IngestState {
  ownerId: string | null;
  jobs: IngestJob[];
  nextCursor: string | null;
  loaded: boolean;
  loading: boolean;
  uploads: UploadEntry[];
  searchRequest: { nonce: number; query?: string; kind?: IngestKind };
  setOwner: (ownerId: string | null) => void;
  upsertJob: (job: IngestJob) => void;
  removeJob: (id: string) => void;
  dismissJob: (id: string) => Promise<void>;
  clearFinished: () => Promise<void>;
  loadJobs: (reset?: boolean) => Promise<void>;
  loadMoreJobs: () => Promise<void>;
  createJob: (
    source: IngestSource,
    playlistId?: string | null,
    force?: boolean,
  ) => Promise<IngestJob | null>;
  retryJob: (id: string) => Promise<void>;
  downloadAnyway: (job: IngestJob) => Promise<IngestJob | null>;
  uploadFiles: (files: File[], playlistId?: string | null) => Promise<void>;
  dismissUpload: (id: string) => void;
  requestSearch: (query?: string, kind?: IngestKind) => void;
}

const PAGE_SIZE = 100;

function uploadErrorMessage(status: number, body: string): string {
  try {
    const parsed: unknown = JSON.parse(body);
    if (
      typeof parsed === "object" &&
      parsed !== null &&
      "error" in parsed &&
      typeof parsed.error === "object" &&
      parsed.error !== null &&
      "message" in parsed.error &&
      typeof parsed.error.message === "string"
    ) {
      return parsed.error.message;
    }
  } catch {
    // The body was not JSON.
  }
  return status > 0 ? `Upload failed with ${status}` : "Upload failed";
}

export const useIngest = create<IngestState>((set, get) => ({
  ownerId: null,
  jobs: [],
  nextCursor: null,
  loaded: false,
  loading: false,
  uploads: [],
  searchRequest: { nonce: 0 },
  setOwner: (ownerId) => {
    if (get().ownerId === ownerId) return;
    set({
      ownerId,
      jobs: [],
      nextCursor: null,
      loaded: false,
      loading: false,
      uploads: [],
    });
  },
  upsertJob: (job) => {
    set((state) => {
      const index = state.jobs.findIndex((item) => item.id === job.id);
      if (index < 0) return { jobs: [...state.jobs, job] };
      const current = state.jobs[index];
      if (current !== undefined && current.updatedAt > job.updatedAt) return state;
      const jobs = [...state.jobs];
      jobs[index] = job;
      return { jobs };
    });
  },
  removeJob: (id) => {
    set((state) => ({ jobs: state.jobs.filter((job) => job.id !== id) }));
  },
  dismissJob: async (id) => {
    get().removeJob(id);
    try {
      await unwrap(api.DELETE("/api/v1/ingest/jobs/{id}", { params: { path: { id } } }));
    } catch (error) {
      toast({ title: "Couldn't dismiss job", description: errorMessage(error) });
      void get().loadJobs(true);
    }
  },
  clearFinished: async () => {
    set((state) => ({ jobs: state.jobs.filter(isActiveJob) }));
    try {
      await unwrap(api.DELETE("/api/v1/ingest/jobs"));
    } catch (error) {
      toast({ title: "Couldn't clear finished jobs", description: errorMessage(error) });
      void get().loadJobs(true);
    }
  },
  loadJobs: async (reset = true) => {
    const state = get();
    if (!reset && (state.loading || state.nextCursor === null)) return;
    if (reset && state.loading) return;
    set({ loading: true });
    try {
      const query: { limit: number; cursor?: string } = { limit: PAGE_SIZE };
      if (!reset && state.nextCursor !== null) query.cursor = state.nextCursor;
      const page = await unwrap(
        api.GET("/api/v1/ingest/jobs", {
          params: { query },
        }),
      );
      set((previous) => ({
        jobs: reset ? page.items : mergeJobs(previous.jobs, page.items),
        nextCursor: page.nextCursor ?? null,
        loaded: true,
        loading: false,
      }));
    } catch (error) {
      set({ loading: false });
      toast({ title: "Couldn't load downloads", description: errorMessage(error) });
    }
  },
  loadMoreJobs: async () => {
    if (get().loading || get().nextCursor === null) return;
    await get().loadJobs(false);
  },
  createJob: async (source, playlistId, force) => {
    const body: { source: IngestSource; playlistId?: string; force?: boolean } = { source };
    if (typeof playlistId === "string" && playlistId.length > 0) body.playlistId = playlistId;
    if (force === true) body.force = true;
    try {
      const job = await unwrap(api.POST("/api/v1/ingest/jobs", { body }));
      get().upsertJob(job);
      return job;
    } catch (error) {
      toast({ title: "Couldn't start download", description: errorMessage(error) });
      return null;
    }
  },
  retryJob: async (id) => {
    try {
      const job = await unwrap(
        api.POST("/api/v1/ingest/jobs/{id}/retry", {
          params: { path: { id } },
          body: {},
        }),
      );
      get().upsertJob(job);
    } catch (error) {
      toast({ title: "Couldn't retry job", description: errorMessage(error) });
    }
  },
  downloadAnyway: (job) => get().createJob(job.source, job.playlistId ?? null, true),
  uploadFiles: async (files, playlistId) => {
    const allowed = files.filter((file) =>
      ALLOWED_UPLOAD_EXTENSIONS.includes(uploadExtension(file.name)),
    );
    if (allowed.length === 0) {
      toast({
        title: "No supported audio files",
        description: "Choose mp3, opus, ogg, flac or m4a files.",
      });
      return;
    }
    if (allowed.length < files.length) {
      toast({ title: "Some files were skipped", description: "Unsupported audio format." });
    }
    const ids = allowed.map((_, index) => `${Date.now()}-${index}-${Math.random()}`);
    const entries: UploadEntry[] = allowed.map((file, index) => ({
      id: ids[index] ?? "",
      name: file.name,
      size: file.size,
      loaded: 0,
      status: "uploading",
    }));
    set((state) => ({ uploads: [...entries, ...state.uploads] }));
    const sizes = allowed.map((file) => file.size);
    const form = new FormData();
    for (const file of allowed) form.append("files[]", file, file.name);
    if (typeof playlistId === "string" && playlistId.length > 0) {
      form.append("playlistId", playlistId);
    }
    const updateUpload = (id: string, patch: Partial<UploadEntry>) => {
      set((state) => ({
        uploads: state.uploads.map((entry) =>
          entry.id === id ? { ...entry, ...patch } : entry,
        ),
      }));
    };
    const uploadIndex = new Map(ids.map((id, index) => [id, index]));
    let lastProgressAt = 0;
    await new Promise<void>((resolve) => {
      const xhr = new XMLHttpRequest();
      xhr.open("POST", "/api/v1/ingest/uploads");
      xhr.setRequestHeader("X-Mukke", "1");
      xhr.upload.onprogress = (event) => {
        if (!event.lengthComputable) return;
        const now = Date.now();
        if (now - lastProgressAt < 100) return;
        lastProgressAt = now;
        const loaded = perFileLoaded(sizes, event.loaded);
        set((state) => ({
          uploads: state.uploads.map((entry) => {
            const index = uploadIndex.get(entry.id);
            return index === undefined
              ? entry
              : { ...entry, loaded: loaded[index] ?? entry.loaded };
          }),
        }));
      };
      xhr.onload = () => {
        if (xhr.status >= 200 && xhr.status < 300) {
          try {
            const job = parseJson<IngestJob>(xhr.responseText);
            get().upsertJob(job);
            ids.forEach((id, index) =>
              updateUpload(id, { loaded: sizes[index] ?? 0, status: "done" }),
            );
            window.setTimeout(() => {
              for (const id of ids) get().dismissUpload(id);
            }, 4000);
          } catch {
            toast({ title: "Upload failed", description: "Unexpected response." });
            ids.forEach((id) => updateUpload(id, { status: "error", error: "Unexpected response" }));
          }
        } else {
          const message = uploadErrorMessage(xhr.status, xhr.responseText);
          ids.forEach((id) => updateUpload(id, { status: "error", error: message }));
          toast({ title: "Upload failed", description: message });
        }
        resolve();
      };
      xhr.onerror = () => {
        ids.forEach((id) =>
          updateUpload(id, { status: "error", error: "Network error" }),
        );
        toast({ title: "Upload failed", description: "Network error" });
        resolve();
      };
      xhr.send(form);
    });
  },
  dismissUpload: (id) => {
    set((state) => ({ uploads: state.uploads.filter((entry) => entry.id !== id) }));
  },
  requestSearch: (query, kind) => {
    set((state) => ({ searchRequest: { nonce: state.searchRequest.nonce + 1, query, kind } }));
  },
}));

export function useActiveJobCount(): number {
  return useIngest((state) =>
    state.jobs.reduce(
      (count, job) => count + (job.status === "queued" || job.status === "running" ? 1 : 0),
      0,
    ),
  );
}
