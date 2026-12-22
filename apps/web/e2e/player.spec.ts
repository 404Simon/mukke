import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: {
    title?: string;
    hasLyrics?: boolean;
    durationMs?: number;
  };
}

interface LibraryTrack {
  id: string;
  title: string;
  hasLyrics: boolean;
}

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => {
    errors.push(String(error));
  });
  page.on("console", (message) => {
    if (message.type() !== "error") return;
    const text = message.text();
    const url = message.location().url;
    if (text.includes("401 (Unauthorized)") && url.endsWith("/api/v1/auth/me")) return;
    if (
      text.startsWith("WebSocket connection to") &&
      text.includes("/api/v1/ws") &&
      text.includes("Unexpected response code: 501")
    ) {
      return;
    }
    if (text.includes("404 (Not Found)") && url.includes("/api/v1/eternal/")) return;
    errors.push(text);
  });
  return errors;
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

async function fetchLibrary(page: Page): Promise<LibraryTrack[]> {
  const response = await page.request.get("/api/v1/sync?since=0&limit=5000");
  expect(response.ok()).toBe(true);
  const body = (await response.json()) as { changes: SyncChange[] };
  return body.changes
    .filter((change) => change.entity === "track" && change.op === "upsert")
    .map((change) => ({
      id: change.id,
      title: change.data?.title ?? "",
      hasLyrics: change.data?.hasLyrics === true,
    }));
}

function orderedTracks(tracks: LibraryTrack[]): LibraryTrack[] {
  const preferred = ["Night", "Morning", "Evening", "Noon", "Dawn", "Dusk"];
  return preferred.flatMap((title) => {
    const found = tracks.find((track) => track.title === title);
    return found === undefined ? [] : [found];
  });
}

async function createPlaylist(page: Page, name: string, trackIds: string[]): Promise<string> {
  const created = await page.request.post("/api/v1/playlists", {
    headers: { "X-Mukke": "1" },
    data: { name, description: "E2E player queue" },
  });
  expect(created.ok()).toBe(true);
  const playlist = (await created.json()) as { id: string };
  const added = await page.request.post(`/api/v1/playlists/${playlist.id}/items`, {
    headers: { "X-Mukke": "1" },
    data: { trackIds },
  });
  expect(added.ok()).toBe(true);
  return playlist.id;
}

function queuePanel(page: Page) {
  return page.getByTestId("queue-panel");
}

test("play, pause, seek, lyrics, full player, eternal, next and reorder queue", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors = watchErrors(page);
  await login(page);
  const tracks = orderedTracks(await fetchLibrary(page));
  expect(tracks.length).toBeGreaterThanOrEqual(4);
  const night = tracks.find((track) => track.title === "Night");
  const morning = tracks.find((track) => track.title === "Morning");
  expect(night).toBeDefined();
  expect(morning).toBeDefined();
  if (night === undefined || morning === undefined) return;
  const playlistId = await createPlaylist(
    page,
    `Player e2e ${Date.now()}`,
    tracks.map((track) => track.id),
  );
  await page.goto(`/playlists/${playlistId}`);
  const items = page.getByTestId("playlist-item");
  await expect(items.first()).toBeVisible({ timeout: 15_000 });
  await expect(items).toHaveCount(tracks.length);

  const repeatButton = page.getByTestId("player-repeat");
  for (let attempt = 0; attempt < 4; attempt += 1) {
    if ((await repeatButton.getAttribute("aria-label")) === "Repeat: one") break;
    await repeatButton.click();
    await page.waitForTimeout(150);
  }
  await expect(repeatButton).toHaveAttribute("aria-label", "Repeat: one");
  await page.getByRole("button", { name: "Play Night" }).click();
  const playerTitle = page.getByTestId("player-title");
  await expect(playerTitle).toHaveText("Night");
  await expect(page).toHaveTitle(/Night/);
  const toggle = page.getByTestId("player-toggle");
  await expect(toggle).toHaveAttribute("aria-label", "Pause");

  const seek = page.getByTestId("player-seek");
  await expect
    .poll(async () => Number(await seek.getAttribute("aria-valuenow")), { timeout: 15_000 })
    .toBeGreaterThanOrEqual(1);

  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-label", "Play");
  const pausedAt = Number(await seek.getAttribute("aria-valuenow"));
  await page.waitForTimeout(400);
  expect(Number(await seek.getAttribute("aria-valuenow"))).toBeLessThanOrEqual(pausedAt + 1);

  const box = await seek.boundingBox();
  expect(box).not.toBeNull();
  if (box !== null) {
    const y = box.y + box.height / 2;
    await page.mouse.move(box.x + box.width * 0.2, y);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.6, y, { steps: 6 });
    await page.mouse.up();
  }
  await expect
    .poll(async () => Number(await seek.getAttribute("aria-valuenow")))
    .toBeGreaterThanOrEqual(1);

  await page.getByTestId("deck-queue").click();
  const rightPanel = page.locator('[data-slot="right-panel"]');
  await expect(rightPanel).toBeVisible();
  await rightPanel.getByRole("button", { name: "Lyrics", exact: true }).click();
  const lyrics = page.getByTestId("lyrics-panel");
  await expect(lyrics).toBeVisible();
  const lyricLine = lyrics.getByTestId("lyric-line").filter({ hasText: "Over the testers" });
  await expect(lyricLine).toBeVisible();
  await lyricLine.click();
  await expect(lyricLine).toHaveAttribute("data-active", "");
  await expect
    .poll(async () => Number(await seek.getAttribute("aria-valuenow")))
    .toBeGreaterThanOrEqual(1);

  await rightPanel.getByRole("button", { name: "Close side panel" }).click();
  await page.getByTestId("player-cover").click();
  await expect(page).toHaveURL(/\/now-playing$/);
  await expect(page.getByTestId("now-playing")).toBeVisible();
  await expect(page.getByTestId("now-playing-title")).toHaveText("Night");
  await expect(
    page.getByTestId("now-playing").getByTestId("lyric-line").first(),
  ).toBeVisible();
  await page.getByTestId("now-playing-back").click();
  await expect(page).toHaveURL(new RegExp(`/playlists/${playlistId}$`));
  await expect(page.getByTestId("now-playing")).toHaveCount(0);

  const eternalButton = page.getByTestId("player-eternal");
  await eternalButton.click();
  await expect(eternalButton).toHaveAttribute("aria-pressed", "true");
  await page.getByTestId("deck-queue").click();
  await rightPanel.getByRole("button", { name: "Beat map", exact: true }).click();
  const eternalPanel = page.getByTestId("eternal-panel");
  await expect(eternalPanel).toBeVisible();
  const eternalCanvas = eternalPanel.getByTestId("eternal-canvas");
  await expect(eternalCanvas).toBeVisible({ timeout: 60_000 });
  await expect
    .poll(() =>
      eternalCanvas.evaluate((element) => {
        const canvas = element as HTMLCanvasElement;
        const context = canvas.getContext("2d");
        if (context === null) return 0;
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        let painted = 0;
        for (let index = 3; index < data.length; index += 4) {
          if ((data[index] ?? 0) > 0) painted += 1;
        }
        return painted;
      }),
    )
    .toBeGreaterThan(50);
  await eternalPanel.getByTestId("eternal-mode-timeline").click();
  await expect(eternalPanel.getByTestId("eternal-canvas")).toBeVisible();
  await eternalButton.click();
  await expect(eternalButton).toHaveAttribute("aria-pressed", "false");
  await expect(eternalPanel.getByText("Eternal mode is off")).toBeVisible();

  await page.getByTestId("player-next").click();
  await expect(playerTitle).toHaveText("Morning");
  await expect(toggle).toHaveAttribute("aria-label", "Play");

  await rightPanel.getByRole("button", { name: "Queue", exact: true }).click();
  await expect(queuePanel(page)).toBeVisible();
  await expect(queuePanel(page).getByTestId("queue-current")).toContainText("Morning");
  const itemTitles = async () =>
    queuePanel(page)
      .getByTestId("queue-item")
      .locator("p.font-medium")
      .allTextContents();
  await expect.poll(itemTitles).toEqual(["Evening", "Noon", "Dawn", "Dusk", "Night"]);

  const duskRow = queuePanel(page)
    .getByTestId("queue-item")
    .filter({ hasText: "Dusk" });
  const eveningRow = queuePanel(page)
    .getByTestId("queue-item")
    .filter({ hasText: "Evening" });
  await duskRow.getByTestId("queue-drag-handle").dragTo(eveningRow, {
    targetPosition: { x: 80, y: 4 },
  });
  await expect.poll(itemTitles).toEqual(["Dusk", "Evening", "Noon", "Dawn", "Night"]);

  await queuePanel(page)
    .getByTestId("queue-item")
    .filter({ hasText: "Noon" })
    .click();
  await expect(playerTitle).toHaveText("Noon");
  await expect(queuePanel(page).getByTestId("queue-current")).toContainText("Noon");

  expect(errors).toEqual([]);
});
