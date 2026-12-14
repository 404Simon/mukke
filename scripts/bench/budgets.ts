import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { existsSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { request as httpRequest } from "node:http";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { DatabaseSync } from "node:sqlite";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const out = resolve(process.argv[2] ?? join(root, "dev-data/bench"));
const dbPath = join(out, "data/mukke.db");
const libraryDir = join(out, "library-music");
const scanMusicDir = join(out, "music");
const bin = process.env.MUKKE_SERVER_BIN ?? join(root, "target/release/mukke-server");
const admin = "bench";
const password = "bench-password-123";

interface Server {
  child: ChildProcess;
  base: string;
  token: string;
}

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function idText(blob: Buffer): string {
  const hex = Buffer.from(blob).toString("hex");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

function freePort(offset: number): number {
  return 4910 + offset;
}

async function waitHealth(base: string, child: ChildProcess): Promise<void> {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    if (child.exitCode !== null) fail(`server exited with code ${child.exitCode}`);
    try {
      const response = await fetch(`${base}/api/v1/healthz`);
      if (response.ok) return;
    } catch {
      // Server still starting.
    }
    await sleep(100);
  }
  fail(`server at ${base} did not become healthy`);
}

async function login(base: string): Promise<string> {
  const response = await fetch(`${base}/api/v1/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Mukke": "1" },
    body: JSON.stringify({ username: admin, password, deviceName: "budgets", client: "desktop" }),
  });
  if (!response.ok) fail(`login failed: ${response.status} ${await response.text()}`);
  const body = (await response.json()) as { token?: string };
  if (body.token === undefined) fail("login did not return a token");
  return body.token;
}

async function startServer(
  dataDir: string,
  musicDir: string,
  port: number,
  fresh: boolean,
): Promise<Server> {
  if (fresh) rmSync(dataDir, { recursive: true, force: true });
  const base = `http://127.0.0.1:${port}`;
  const child = spawn(bin, ["serve"], {
    cwd: root,
    env: {
      ...process.env,
      MUKKE_BIND: `127.0.0.1:${port}`,
      MUKKE_DATA_DIR: dataDir,
      MUKKE_MUSIC_DIR: musicDir,
      MUKKE_COOKIE_SECURE: "false",
      MUKKE_LOGIN_LIMIT: "1000",
      MUKKE_ADMIN_USERNAME: admin,
      MUKKE_ADMIN_PASSWORD: password,
      MUKKE_YTDLP_AUTO_UPDATE: "false",
      MUKKE_LOG: "warn",
    },
    stdio: ["ignore", "ignore", "inherit"],
  });
  await waitHealth(base, child);
  const token = await login(base);
  return { child, base, token };
}

function stopServer(server: Server): void {
  if (server.child.exitCode === null) {
    server.child.kill("SIGKILL");
  }
}

async function scanStatus(server: Server): Promise<{
  running: boolean;
  filesSeen: number;
  filesChanged: number;
  startedAt?: number;
  finishedAt?: number;
}> {
  const response = await fetch(`${server.base}/api/v1/admin/scan`, {
    headers: { Authorization: `Bearer ${server.token}` },
  });
  if (!response.ok) fail(`scan status failed: ${response.status}`);
  return (await response.json()) as {
    running: boolean;
    filesSeen: number;
    filesChanged: number;
    startedAt?: number;
    finishedAt?: number;
  };
}

async function waitScan(server: Server, seen: number): Promise<void> {
  for (let attempt = 0; attempt < 2400; attempt += 1) {
    const status = await scanStatus(server);
    if (!status.running && status.filesSeen >= seen) return;
    await sleep(25);
  }
  fail("initial scan did not finish");
}

function idleRssBytes(pid: number): number {
  const status = readFileSync(`/proc/${pid}/status`, "utf8");
  const match = /VmRSS:\s+(\d+)\s+kB/.exec(status);
  if (match === null) fail("could not read VmRSS");
  return Number(match[1]) * 1024;
}

function percentile(samples: number[], percent: number): number {
  const sorted = [...samples].sort((a, b) => a - b);
  const index = Math.ceil((sorted.length * percent) / 100) - 1;
  return sorted[Math.max(0, index)] ?? 0;
}

function rawSync(
  base: string,
  token: string,
  path: string,
): Promise<{ headerMs: number; totalMs: number; wireBytes: number; contentEncoding: string; body: Buffer }> {
  return new Promise((resolvePromise, reject) => {
    const started = performance.now();
    let headerMs = 0;
    const url = new URL(path, base);
    const req = httpRequest(
      {
        hostname: url.hostname,
        port: Number(url.port),
        path: `${url.pathname}${url.search}`,
        headers: { Authorization: `Bearer ${token}`, "Accept-Encoding": "zstd" },
      },
      (response) => {
        headerMs = performance.now() - started;
        const chunks: Buffer[] = [];
        response.on("data", (chunk: Buffer) => chunks.push(chunk));
        response.on("end", () => {
          resolvePromise({
            headerMs,
            totalMs: performance.now() - started,
            wireBytes: Buffer.concat(chunks).length,
            contentEncoding: String(response.headers["content-encoding"] ?? "identity"),
            body: Buffer.concat(chunks),
          });
        });
      },
    );
    req.on("error", reject);
    req.end();
  });
}

async function timedFetch(base: string, token: string, path: string): Promise<number> {
  const started = performance.now();
  const response = await fetch(`${base}${path}`, {
    headers: { Authorization: `Bearer ${token}` },
  });
  await response.arrayBuffer();
  if (!response.ok) fail(`GET ${path} returned ${response.status}`);
  return performance.now() - started;
}

async function measureP99(
  server: Server,
  paths: string[],
  rounds = 3,
): Promise<number> {
  let best = Number.POSITIVE_INFINITY;
  for (let round = 0; round < rounds; round += 1) {
    for (const path of paths.slice(0, 10)) await timedFetch(server.base, server.token, path);
    const samples: number[] = [];
    for (const path of paths) samples.push(await timedFetch(server.base, server.token, path));
    best = Math.min(best, percentile(samples, 99));
  }
  return best;
}

function initialJsGzipBytes(distDir: string): number {
  const html = readFileSync(join(distDir, "index.html"), "utf8");
  const match = /<script[^>]*type="module"[^>]*src="\/([^"]+)"/.exec(html);
  if (match?.[1] === undefined) fail("no module entry in dist/index.html");
  const pending = [match[1]];
  const seen = new Set<string>();
  let total = 0;
  while (pending.length > 0) {
    const name = pending.pop();
    if (name === undefined || seen.has(name)) continue;
    seen.add(name);
    if (!name.endsWith(".js")) continue;
    const code = readFileSync(join(distDir, name), "utf8");
    total += gzipSync(Buffer.from(code)).length;
    for (const imported of code.matchAll(/(?:from|import)\s*["']\.\/([^"']+)["']/g)) {
      if (imported[1] !== undefined) pending.push(`assets/${imported[1]}`);
    }
  }
  return total;
}

async function main(): Promise<void> {
  if (!existsSync(bin)) fail(`missing ${bin}; run cargo build --release -p mukke-server`);
  if (!existsSync(dbPath)) {
    const result = spawnSync("node", [join(root, "scripts/bench/generate-library.ts"), out], {
      cwd: root,
      stdio: "inherit",
    });
    if (result.status !== 0) fail("generate-library failed");
  }
  const db = new DatabaseSync(dbPath, { readOnly: true });
  const trackIds = db
    .prepare("SELECT id FROM tracks ORDER BY rowid LIMIT 100")
    .all()
    .map((row) => idText(row.id as Buffer));
  const albumIds = db
    .prepare("SELECT id FROM albums ORDER BY rowid LIMIT 100")
    .all()
    .map((row) => idText(row.id as Buffer));
  const artistIds = db
    .prepare("SELECT id FROM artists ORDER BY rowid LIMIT 100")
    .all()
    .map((row) => idText(row.id as Buffer));
  db.close();

  const server = await startServer(join(out, "data"), libraryDir, freePort(0), false);
  try {
    await waitScan(server, 20_000);
    const initial = await scanStatus(server);
    if (initial.filesChanged !== 0) fail(`startup scan changed ${initial.filesChanged} generated tracks`);
    await sleep(500);
    const rss = idleRssBytes(server.child.pid ?? 0);

    let syncHeaders = Number.POSITIVE_INFINITY;
    let syncTotal = Number.POSITIVE_INFINITY;
    let syncBytes = 0;
    let syncEncoding = "";
    for (let round = 0; round < 5; round += 1) {
      const result = await rawSync(server.base, server.token, "/api/v1/sync?since=0");
      syncHeaders = Math.min(syncHeaders, result.headerMs);
      syncTotal = Math.min(syncTotal, result.totalMs);
      syncBytes = result.wireBytes;
      syncEncoding = result.contentEncoding;
    }
    if (!syncEncoding.includes("zstd")) fail(`sync was encoded with ${syncEncoding}`);

    const detailPaths = {
      track: trackIds.map((id) => `/api/v1/tracks/${id}`),
      album: albumIds.map((id) => `/api/v1/albums/${id}`),
      artist: artistIds.map((id) => `/api/v1/artists/${id}`),
    };
    const detailTrack = await measureP99(server, detailPaths.track);
    const detailAlbum = await measureP99(server, detailPaths.album);
    const detailArtist = await measureP99(server, detailPaths.artist);
    const searchP99 = await measureP99(
      server,
      Array.from({ length: 100 }, () => "/api/v1/search?q=199"),
    );

    console.log(`sync header ms: ${syncHeaders.toFixed(2)}`);
    console.log(`sync total ms: ${syncTotal.toFixed(2)}`);
    console.log(`sync zstd wire bytes: ${syncBytes} (${(syncBytes / 1024 / 1024).toFixed(3)} MiB)`);
    console.log(`detail track p99 ms: ${detailTrack.toFixed(2)}`);
    console.log(`detail album p99 ms: ${detailAlbum.toFixed(2)}`);
    console.log(`detail artist p99 ms: ${detailArtist.toFixed(2)}`);
    console.log(`search p99 ms: ${searchP99.toFixed(2)}`);
    console.log(`idle rss bytes: ${rss} (${(rss / 1024 / 1024).toFixed(1)} MiB)`);
  } finally {
    stopServer(server);
  }

  const scanServer = await startServer(join(out, "scan-data"), scanMusicDir, freePort(1), true);
  try {
    await waitScan(scanServer, 2_000);
    let bestScan = Number.POSITIVE_INFINITY;
    for (let round = 0; round < 3; round += 1) {
      const before = await scanStatus(scanServer);
      const started = performance.now();
      const response = await fetch(`${scanServer.base}/api/v1/admin/scan`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${scanServer.token}`,
          "Content-Type": "application/json",
          "X-Mukke": "1",
        },
        body: JSON.stringify({ full: false }),
      });
      if (response.status !== 202) fail(`scan start returned ${response.status}`);
      let done = false;
      while (!done) {
        await sleep(5);
        const status = await scanStatus(scanServer);
        done =
          !status.running &&
          status.filesSeen === 2_000 &&
          status.finishedAt !== before.finishedAt;
        if (done && status.filesChanged !== 0) {
          fail(`rescan changed ${status.filesChanged} files`);
        }
      }
      bestScan = Math.min(bestScan, (performance.now() - started) / 1000);
    }
    console.log(`rescan 2000 ms: ${(bestScan * 1000).toFixed(1)}`);
  } finally {
    stopServer(scanServer);
  }

  const dist = join(root, "apps/web/dist");
  if (existsSync(join(dist, "index.html"))) {
    const bytes = initialJsGzipBytes(dist);
    console.log(`initial js gzip bytes: ${bytes} (${(bytes / 1024).toFixed(1)} KiB)`);
  } else {
    console.log("initial js gzip bytes: skipped (run pnpm -C apps/web build)");
  }
}

await main();
