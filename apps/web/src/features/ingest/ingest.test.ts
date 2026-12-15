import { beforeEach, describe, expect, test, vi } from "vitest";
import {
  clampProgress,
  looksLikeUrl,
  mergeJobs,
  perFileLoaded,
  splitJobs,
  stageLabel,
  uploadExtension,
} from "./helpers";
import { useIngest } from "./store";
import type { IngestJob } from "./types";

const mocks = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  toast: vi.fn(),
}));

vi.mock("../../api/client", () => ({
  api: {
    GET: (...args: unknown[]) => mocks.get(...args),
    POST: (...args: unknown[]) => mocks.post(...args),
  },
  unwrap: async (result: unknown) => {
    const resolved = (await result) as { data?: unknown; error?: unknown };
    if (resolved.error !== undefined) throw resolved.error;
    return resolved.data;
  },
}));

vi.mock("../../ui/toast", () => ({ toast: mocks.toast }));

function job(id: string, status: IngestJob["status"], createdAt: number, updatedAt = createdAt): IngestJob {
  return {
    id,
    source: { type: "ytmusic", kind: "song", sourceId: `src-${id}` },
    title: `Job ${id}`,
    status,
    stage: status === "running" ? "download" : null,
    progress: status === "running" ? 0.25 : 1,
    error: null,
    playlistId: null,
    items: [],
    createdAt,
    updatedAt,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  useIngest.setState({
    ownerId: "user-1",
    jobs: [],
    nextCursor: null,
    loaded: false,
    loading: false,
    uploads: [],
    searchRequest: { nonce: 0 },
  });
});

describe("ingest helpers", () => {
  test("detects pasted URLs but not search terms", () => {
    expect(looksLikeUrl("https://music.youtube.com/watch?v=abc")).toBe(true);
    expect(looksLikeUrl("www.example.com/track")).toBe(true);
    expect(looksLikeUrl("http://example.com/a b")).toBe(false);
    expect(looksLikeUrl("morning light")).toBe(false);
    expect(looksLikeUrl("")).toBe(false);
  });

  test("splits active jobs from finished jobs with running first", () => {
    const jobs = [
      job("done-old", "done", 1),
      job("queued", "queued", 5),
      job("running", "running", 3),
      job("failed", "failed", 4),
      job("done-new", "done", 6),
    ];
    const { active, finished } = splitJobs(jobs);
    expect(active.map((item) => item.id)).toEqual(["running", "queued"]);
    expect(finished.map((item) => item.id)).toEqual(["done-new", "failed", "done-old"]);
    expect(stageLabel("download")).toBe("Downloading");
    expect(stageLabel(null)).toBe("Queued");
    expect(clampProgress(-1)).toBe(0);
    expect(clampProgress(4)).toBe(1);
    expect(clampProgress(Number.NaN)).toBe(0);
  });

  test("maps aggregate upload progress to each file", () => {
    expect(perFileLoaded([100, 200, 50], 150)).toEqual([100, 50, 0]);
    expect(perFileLoaded([100, 200], 1000)).toEqual([100, 200]);
    expect(uploadExtension("Song.FLAC")).toBe("flac");
    expect(uploadExtension("noext")).toBe("");
  });

  test("merges job lists without regressing older updates", () => {
    const newer = job("a", "running", 1, 20);
    const older = job("a", "queued", 1, 10);
    const other = job("b", "done", 2, 2);
    expect(mergeJobs([newer], [older, other]).map((item) => `${item.id}:${item.status}`)).toEqual([
      "a:running",
      "b:done",
    ]);
  });
});

describe("ingest store", () => {
  test("upserts jobs and ignores stale updates", () => {
    const store = useIngest.getState();
    store.upsertJob(job("a", "queued", 1, 10));
    store.upsertJob(job("a", "running", 1, 20));
    expect(useIngest.getState().jobs[0]?.status).toBe("running");
    store.upsertJob(job("a", "queued", 1, 5));
    expect(useIngest.getState().jobs[0]?.status).toBe("running");
  });

  test("pages through jobs and appends the next page", async () => {
    const first = job("a", "done", 2);
    const second = job("b", "done", 1);
    mocks.get
      .mockResolvedValueOnce({ data: { items: [first], nextCursor: "cursor-1" } })
      .mockResolvedValueOnce({ data: { items: [second] } });
    await useIngest.getState().loadJobs(true);
    expect(useIngest.getState().jobs.map((item) => item.id)).toEqual(["a"]);
    expect(useIngest.getState().nextCursor).toBe("cursor-1");
    await useIngest.getState().loadMoreJobs();
    expect(useIngest.getState().jobs.map((item) => item.id).sort()).toEqual(["a", "b"]);
    expect(useIngest.getState().nextCursor).toBeNull();
    expect(mocks.get).toHaveBeenLastCalledWith("/api/v1/ingest/jobs", {
      params: { query: { limit: 100, cursor: "cursor-1" } },
    });
  });

  test("creates jobs with playlist and force, retries failed jobs", async () => {
    const created = job("new", "queued", 10);
    mocks.post.mockResolvedValueOnce({ data: created });
    const result = await useIngest
      .getState()
      .createJob({ type: "ytmusic", kind: "song", sourceId: "abc" }, "pl-1", true);
    expect(result?.id).toBe("new");
    expect(mocks.post).toHaveBeenCalledWith("/api/v1/ingest/jobs", {
      body: {
        source: { type: "ytmusic", kind: "song", sourceId: "abc" },
        playlistId: "pl-1",
        force: true,
      },
    });
    const retried = job("fail", "queued", 11);
    mocks.post.mockResolvedValueOnce({ data: retried });
    await useIngest.getState().retryJob("fail");
    expect(mocks.post).toHaveBeenLastCalledWith("/api/v1/ingest/jobs/{id}/retry", {
      params: { path: { id: "fail" } },
      body: {},
    });
  });

  test("download anyway starts a forced copy of the job source", async () => {
    const duplicate = {
      ...job("dup", "duplicate", 1),
      playlistId: "pl-9",
    };
    mocks.post.mockResolvedValueOnce({ data: job("forced", "queued", 2) });
    await useIngest.getState().downloadAnyway(duplicate);
    expect(mocks.post).toHaveBeenCalledWith("/api/v1/ingest/jobs", {
      body: {
        source: duplicate.source,
        playlistId: "pl-9",
        force: true,
      },
    });
  });

  test("resets state when the owner changes", () => {
    useIngest.getState().upsertJob(job("a", "running", 1));
    useIngest.getState().setOwner("user-2");
    expect(useIngest.getState().jobs).toEqual([]);
    expect(useIngest.getState().loaded).toBe(false);
  });
});
