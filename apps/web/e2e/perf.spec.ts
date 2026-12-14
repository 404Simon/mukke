import { spawn, execFileSync, type ChildProcess } from "node:child_process";
import { createServer } from "node:net";
import { fileURLToPath } from "node:url";
import { expect, request as playwrightRequest, test } from "@playwright/test";
import { build } from "vite";

const webRoot = fileURLToPath(new URL("..", import.meta.url));
const apiPort = process.env.MUKKE_API_PORT ?? "4747";
const webPort = Number(process.env.MUKKE_WEB_PORT ?? "5173");
const BUDGET_MS = 300;
const RUNS = 5;

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      const port = typeof address === "object" && address !== null ? address.port : 0;
      server.close(() => resolve(port));
    });
  });
}

async function waitForServer(url: string, timeoutMs: number, child?: ChildProcess): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (child !== undefined && child.exitCode !== null) {
      throw new Error(`server at ${url} exited with ${child.exitCode}`);
    }
    try {
      const response = await fetch(url);
      if (response.ok) return;
    } catch {
      // Server still starting.
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`server at ${url} did not start`);
}

interface PerfWindow {
  __perf?: { interactiveAt: number | null; error: string | null };
}

test.describe.configure({ mode: "serial" });

test("budget: warm start with 20,000 tracks is interactive under 300 ms", async ({ page }) => {
  test.setTimeout(180_000);
  execFileSync("pnpm", ["build"], {
    cwd: webRoot,
    stdio: "pipe",
    env: { ...process.env, MUKKE_API_PORT: apiPort, MUKKE_WEB_PORT: String(webPort) },
  });
  await build({
    configFile: false,
    root: webRoot,
    logLevel: "warn",
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    build: {
      outDir: "dist",
      emptyOutDir: false,
      minify: false,
      lib: {
        entry: fileURLToPath(new URL("./perf-seed.ts", import.meta.url)),
        formats: ["es"],
        fileName: () => "perf-seed.js",
      },
    },
  });

  const previewPort = await freePort();
  const previewUrl = `http://localhost:${previewPort}`;
  let preview: ChildProcess | null = null;
  try {
    preview = spawn(
      "pnpm",
      ["exec", "vite", "preview", "--port", String(previewPort), "--strictPort", "--host", "127.0.0.1"],
      {
        cwd: webRoot,
        stdio: "ignore",
        detached: true,
        env: { ...process.env, MUKKE_API_PORT: apiPort, MUKKE_WEB_PORT: String(webPort) },
      },
    );
    await waitForServer(`${previewUrl}/`, 30_000, preview);

    const bootstrap = await playwrightRequest.newContext({ baseURL: previewUrl });
    const login = await bootstrap.post("/api/v1/auth/login", {
      headers: { "X-Mukke": "1" },
      data: { username: "dev", password: "dev", deviceName: "e2e perf seed", client: "web" },
    });
    expect(login.ok()).toBe(true);
    const me = (await (await bootstrap.get("/api/v1/auth/me")).json()) as {
      user: { id: string };
    };
    const sync = (await (await bootstrap.get("/api/v1/sync?since=0&limit=5000")).json()) as {
      serverSeq: number;
    };
    await bootstrap.dispose();

    await page.goto(`${previewUrl}/login`, { waitUntil: "domcontentloaded" });
    const seeded = await page.evaluate(
      async ({ userId, since }) => {
        const modulePath = "/perf-seed.js";
        const seedModule = (await import(/* @vite-ignore */ modulePath)) as {
          seedLibrary: (userId: string, since: number) => Promise<void>;
        };
        await seedModule.seedLibrary(userId, since);
        const request = indexedDB.open("mukke");
        return new Promise<number>((resolve, reject) => {
          request.onerror = () => reject(request.error);
          request.onsuccess = () => {
            const db = request.result;
            const tx = db.transaction("tracks", "readonly");
            const count = tx.objectStore("tracks").count();
            count.onsuccess = () => resolve(count.result);
            count.onerror = () => reject(count.error);
          };
        });
      },
      { userId: me.user.id, since: sync.serverSeq },
    );
    expect(seeded).toBe(20_000);

    const session = await page.request.post(`${previewUrl}/api/v1/auth/login`, {
      headers: { "X-Mukke": "1" },
      data: { username: "dev", password: "dev", deviceName: "e2e perf web", client: "web" },
    });
    expect(session.ok()).toBe(true);

    await page.addInitScript(() => {
      const path = location.pathname;
      if (path !== "/" && path !== "/tracks") return;
      const state: { interactiveAt: number | null; error: string | null } = {
        interactiveAt: null,
        error: null,
      };
      (window as unknown as PerfWindow).__perf = state;
      let clicked = false;
      const timeout = setTimeout(() => {
        if (state.interactiveAt === null && state.error === null) state.error = "timeout";
        observer.disconnect();
      }, 10_000);
      const finish = () => {
        state.interactiveAt = performance.now();
        clearTimeout(timeout);
        observer.disconnect();
      };
      const check = () => {
        if (state.interactiveAt !== null || state.error !== null) return;
        if (path === "/tracks") {
          const row = document.querySelector('[data-testid="track-row"]');
          if (row === null) return;
          if (!clicked) {
            clicked = true;
            const target = row.querySelector('[data-testid="track-select"]') ?? row;
            (target as HTMLElement).click();
          }
          const bar = document.querySelector('[data-testid="selection-bar"]');
          if (bar !== null && (bar.textContent ?? "").includes("1 selected")) finish();
          return;
        }
        if (location.pathname.startsWith("/albums/")) {
          finish();
          return;
        }
        const card = document.querySelector(
          '[data-testid="home-recently-added"] [data-testid="album-card"] a',
        );
        if (card === null) return;
        if (!clicked) {
          clicked = true;
          (card as HTMLElement).click();
        }
      };
      const observer = new MutationObserver(check);
      observer.observe(document, { childList: true, subtree: true, attributes: true });
      check();
    });

    const best: Record<string, number> = {};
    for (const path of ["/", "/tracks"]) {
      const times: number[] = [];
      for (let run = 0; run < RUNS; run += 1) {
        await page.goto(`${previewUrl}${path}`, { waitUntil: "commit" });
        await page.waitForFunction(
          () => {
            const state = (window as unknown as PerfWindow).__perf;
            return state !== undefined && (state.interactiveAt !== null || state.error !== null);
          },
          undefined,
          { timeout: 15_000 },
        );
        const state = await page.evaluate(
          () => (window as unknown as PerfWindow).__perf ?? { interactiveAt: null, error: "missing" },
        );
        expect(state.error, `${path} run ${run + 1}`).toBeNull();
        expect(state.interactiveAt).not.toBeNull();
        times.push(state.interactiveAt as number);
      }
      best[path] = Math.min(...times);
      console.info(
        `warm start ${path}: best ${best[path]!.toFixed(1)} ms of [${times
          .map((time) => time.toFixed(1))
          .join(", ")}] ms`,
      );
    }
    for (const path of ["/", "/tracks"]) {
      expect(best[path], `warm start ${path}`).toBeLessThan(BUDGET_MS);
    }
  } finally {
    if (preview?.pid !== undefined) {
      try {
        process.kill(-preview.pid, "SIGTERM");
      } catch {
        preview.kill();
      }
    }
  }
});
