import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const require = createRequire(join(root, "apps/web/package.json"));
const { chromium } = require("@playwright/test") as typeof import("@playwright/test");
const base = process.argv[2];
if (base === undefined) {
  console.error("usage: node scripts/bench/browser-budgets.ts <base-url>");
  process.exit(2);
}
const username = process.env.MUKKE_E2E_USERNAME ?? "dev";
const password =
  process.env.MUKKE_E2E_PASSWORD ??
  (process.env.MUKKE_E2E_RELEASE === "1" ? "dev-password-123" : "dev");
const baseUrl = base.replace(/\/$/, "");

async function main(): Promise<void> {
  const browser = await chromium.launch();
  const context = await browser.newContext({ baseURL: baseUrl });
  const page = await context.newPage();
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  const sync = page.waitForResponse(
    (response: { url(): string; ok(): boolean }) =>
      response.url().includes("/api/v1/sync") && response.ok(),
  );
  await page.getByRole("button", { name: "Sign in" }).click();
  await sync;
  await page.locator('[data-slot="sidebar"]').waitFor();
  const response = await page.request.get("/api/v1/sync?since=0&limit=5000");
  const body = (await response.json()) as {
    changes: { entity: string; op: string; id: string; data?: { title?: string; albumId?: string } }[];
  };
  const albums = body.changes.filter((change) => change.entity === "album" && change.op === "upsert");
  const tracks = body.changes.filter((change) => change.entity === "track" && change.op === "upsert");
  const album =
    albums.find((item) => item.data?.title === "First Light") ??
    albums.find((item) => tracks.some((track) => track.data?.albumId === item.id));
  if (album === undefined) throw new Error("no album in library");
  await page.close();

  const times: number[] = [];
  for (let run = 0; run < 5; run += 1) {
    const measurePage = await context.newPage();
    await measurePage.addInitScript(() => {
      const windowState = window as unknown as {
        __sound?: { clickAt: number | null; playingAt: number | null };
      };
      windowState.__sound = { clickAt: null, playingAt: null };
      document.addEventListener(
        "click",
        (event) => {
          const target = event.target as Element | null;
          const button = target?.closest?.("button");
          if (button === null || button === undefined) return;
          if (
            button.getAttribute("data-testid") === "album-play" ||
            (button.textContent ?? "").trim() === "Play"
          ) {
            windowState.__sound!.clickAt = performance.now();
          }
        },
        true,
      );
      const originalPlay = HTMLMediaElement.prototype.play;
      HTMLMediaElement.prototype.play = function patchedPlay(this: HTMLMediaElement) {
        this.addEventListener(
          "playing",
          () => {
            if (windowState.__sound!.playingAt === null) {
              windowState.__sound!.playingAt = performance.now();
            }
          },
          { once: true },
        );
        return originalPlay.call(this);
      };
    });
    await measurePage.goto(`/albums/${album.id}`);
    await measurePage.getByTestId("album-play").waitFor();
    await measurePage.getByTestId("album-play").click();
    await measurePage.waitForFunction(() => {
      const state = (window as unknown as { __sound?: { playingAt: number | null } }).__sound;
      return state?.playingAt !== null && state?.playingAt !== undefined;
    });
    const result = await measurePage.evaluate(() => {
      const state = (window as unknown as { __sound?: { clickAt: number | null; playingAt: number | null } })
        .__sound;
      if (state?.clickAt === null || state?.clickAt === undefined || state.playingAt === null) {
        throw new Error("missing sound timing");
      }
      return state.playingAt - state.clickAt;
    });
    times.push(result);
    await measurePage.close();
  }
  const best = Math.min(...times);
  console.log(
    `click to first sound ms: best ${best.toFixed(1)} of [${times.map((time) => time.toFixed(1)).join(", ")}]`,
  );
  await context.close();
  await browser.close();
}

await main();
