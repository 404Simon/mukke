import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: { title?: string; albumId?: string; discNo?: number; trackNo?: number };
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
  const albums = body.changes.filter((change) => change.entity === "album" && change.op === "upsert");
  const tracks = body.changes.filter((change) => change.entity === "track" && change.op === "upsert");
  const album =
    albums.find(
      (item) =>
        item.data?.title === "First Light" &&
        tracks.filter((track) => track.data?.albumId === item.id).length >= 2,
    ) ?? albums.find((item) => tracks.some((track) => track.data?.albumId === item.id));
  expect(album).toBeDefined();
  if (album === undefined) return;
  const albumTracks = tracks
    .filter((track) => track.data?.albumId === album.id)
    .sort(
      (left, right) =>
        (left.data?.discNo ?? 0) - (right.data?.discNo ?? 0) ||
        (left.data?.trackNo ?? 0) - (right.data?.trackNo ?? 0),
    );
  expect(albumTracks.length).toBeGreaterThanOrEqual(2);
  const first = albumTracks[0]!;
  const second = albumTracks[1]!;

  await page.goto(`/albums/${album.id}`);
  await expect(page.getByTestId("album-title")).toHaveText(album.data?.title ?? "");
  await page.getByTestId("album-play").click();
  const playerTitle = page.getByTestId("player-title");
  const toggle = page.getByTestId("player-toggle");
  await expect(playerTitle).toHaveText(first.data?.title ?? "");
  await expect(toggle).toHaveAttribute("aria-label", "Pause");
  await expect(playerTitle).toHaveText(second.data?.title ?? "", { timeout: 20_000 });
  await expect(toggle).toHaveAttribute("aria-label", "Pause");
  await expect
    .poll(async () => Number(await page.getByTestId("player-seek").getAttribute("aria-valuenow")))
    .toBeGreaterThanOrEqual(0);
});
