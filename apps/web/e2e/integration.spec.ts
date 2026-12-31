import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: { title?: string };
}

async function login(page: Page): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  const sync = page.waitForResponse(
    (response) => response.url().includes("/api/v1/sync") && response.ok(),
  );
  await page.getByRole("button", { name: "Sign in" }).click();
  await sync;
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
}

test("release health and playing an album through the track boundary", async ({ page, request }) => {
  const health = await request.get("/api/v1/healthz");
  expect(health.ok()).toBe(true);
  expect(await health.text()).toBe("ok");
  const version = await request.get("/api/v1/version");
  expect(version.ok()).toBe(true);
  const versionBody = (await version.json()) as { version: string; eternalCoreVersion: string };
  expect(versionBody.version.length).toBeGreaterThan(0);
  expect(versionBody.eternalCoreVersion.length).toBeGreaterThan(0);

  await login(page);
  const sync = await page.request.get("/api/v1/sync?since=0&limit=5000");
  expect(sync.ok()).toBe(true);
  const body = (await sync.json()) as { changes: SyncChange[] };
  const album = body.changes.find(
    (change) =>
      change.entity === "album" && change.op === "upsert" && change.data?.title === "Second Wind",
  );
  expect(album).toBeDefined();

  await page.goto(`/albums/${album?.id}`);
  await expect(page.getByTestId("album-title")).toHaveText("Second Wind");
  await page.getByTestId("album-play").click();
  const playerTitle = page.getByTestId("player-title");
  const toggle = page.getByTestId("player-toggle");
  await expect(playerTitle).toHaveText("Dawn");
  await expect(toggle).toHaveAttribute("aria-label", "Pause");
  await expect(playerTitle).toHaveText("Night", { timeout: 20_000 });
  await expect(toggle).toHaveAttribute("aria-label", "Pause");
  await expect
    .poll(async () => Number(await page.getByTestId("player-seek").getAttribute("aria-valuenow")))
    .toBeGreaterThanOrEqual(0);
});
