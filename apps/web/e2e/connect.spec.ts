import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: { title?: string };
}

interface LibraryTrack {
  id: string;
  title: string;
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
    .map((change) => ({ id: change.id, title: change.data?.title ?? "" }));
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
    data: { name, description: "Connect e2e" },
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

async function deviceId(page: Page): Promise<string> {
  const id = await page.evaluate(() => localStorage.getItem("mukke-device-id"));
  expect(id).toBeTruthy();
  return id ?? "";
}

async function waitForPicker(page: Page): Promise<void> {
  await expect(page.getByTestId("connect-device-picker")).toBeVisible({ timeout: 15_000 });
}

async function openQueue(page: Page): Promise<void> {
  const panel = page.locator('[data-slot="right-panel"]');
  if (!(await panel.isVisible())) {
    await page.getByTestId("deck-queue").click();
  }
  await expect(panel).toBeVisible();
  await panel.getByRole("button", { name: "Queue", exact: true }).click();
  await expect(page.getByTestId("queue-panel")).toBeVisible();
}

async function queueTitles(page: Page): Promise<string[]> {
  return page
    .getByTestId("queue-panel")
    .getByTestId("queue-item")
    .locator("p.font-medium")
    .allTextContents();
}

function origin(): string {
  return String(test.info().project.use.baseURL);
}

test("two browsers share one session, control it, reorder and hand off eternal mode", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const contextA = await browser.newContext({ baseURL: origin() });
  const contextB = await browser.newContext({ baseURL: origin() });
  const pageA = await contextA.newPage();
  const pageB = await contextB.newPage();
  const errorsA = watchErrors(pageA);
  const errorsB = watchErrors(pageB);
  try {
    await login(pageA);
    await login(pageB);
    await waitForPicker(pageA);
    await waitForPicker(pageB);
    const idA = await deviceId(pageA);
    const idB = await deviceId(pageB);
    expect(idA).not.toBe(idB);

    const tracks = orderedTracks(await fetchLibrary(pageA));
    expect(tracks.length).toBeGreaterThanOrEqual(4);
    const playlistId = await createPlaylist(
      pageA,
      `Connect e2e ${Date.now()}`,
      tracks.map((track) => track.id),
    );
    await pageA.goto(`/playlists/${playlistId}`);
    const items = pageA.getByTestId("playlist-item");
    await expect(items.first()).toBeVisible({ timeout: 15_000 });
    await expect(items).toHaveCount(tracks.length);

    await pageA.getByRole("button", { name: "Play Night" }).click();
    await expect(pageA.getByTestId("player-title")).toHaveText("Night");
    await expect(pageA.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause");
    await expect
      .poll(async () => Number(await pageA.getByTestId("player-seek").getAttribute("aria-valuenow")))
      .toBeGreaterThanOrEqual(1);
    await expect(pageB.getByTestId("player-title")).toHaveText("Night", { timeout: 10_000 });

    await pageA.getByTestId("connect-device-picker").click();
    const itemB = pageA.locator(
      `[data-testid="connect-device-item"][data-device-id="${idB}"]`,
    );
    await expect(itemB).toBeVisible({ timeout: 10_000 });
    await itemB.click();

    await expect(pageB.getByTestId("connect-device-picker")).toHaveAttribute(
      "aria-label",
      /\(this device\)$/,
      { timeout: 10_000 },
    );
    await expect(pageB.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause", {
      timeout: 10_000,
    });
    await expect(pageA.getByTestId("connect-device-picker")).toHaveAttribute(
      "aria-label",
      /^Playing on /,
      { timeout: 10_000 },
    );
    await expect
      .poll(async () => Number(await pageB.getByTestId("player-seek").getAttribute("aria-valuenow")))
      .toBeGreaterThanOrEqual(1);
    await expect
      .poll(
        async () => {
          const a = Number(
            await pageA.getByTestId("player-seek").getAttribute("aria-valuenow"),
          );
          const b = Number(
            await pageB.getByTestId("player-seek").getAttribute("aria-valuenow"),
          );
          return Math.abs(a - b);
        },
        { timeout: 5_000 },
      )
      .toBeLessThanOrEqual(1);

    await pageA.getByTestId("player-toggle").click();
    await expect(pageA.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Play", {
      timeout: 10_000,
    });
    await expect(pageB.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Play", {
      timeout: 10_000,
    });

    await openQueue(pageB);
    const titles = await queueTitles(pageB);
    expect(titles.length).toBeGreaterThanOrEqual(3);
    const source = titles[titles.length - 1];
    const target = titles[0];
    expect(source).toBeDefined();
    expect(target).toBeDefined();
    if (source === undefined || target === undefined) return;
    const expected = [source, ...titles.slice(0, -1)];
    const sourceRow = pageB
      .getByTestId("queue-panel")
      .getByTestId("queue-item")
      .filter({ hasText: source });
    const targetRow = pageB
      .getByTestId("queue-panel")
      .getByTestId("queue-item")
      .filter({ hasText: target });
    await sourceRow.getByTestId("queue-drag-handle").dragTo(targetRow, {
      targetPosition: { x: 80, y: 4 },
    });
    await expect.poll(() => queueTitles(pageB)).toEqual(expected);
    await openQueue(pageA);
    await expect.poll(() => queueTitles(pageA)).toEqual(expected);

    await pageB.getByTestId("player-eternal").click();
    await expect(pageB.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "true");
    await expect(pageA.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "true", {
      timeout: 10_000,
    });
    await pageB.getByTestId("connect-device-picker").click();
    await expect(pageB.getByTestId("connect-eternal-note")).toContainText(
      "Eternal mode restarts on the new device",
    );
    const itemA = pageB.locator(
      `[data-testid="connect-device-item"][data-device-id="${idA}"]`,
    );
    await expect(itemA).toBeVisible();
    await itemA.click();
    await expect(pageA.getByTestId("connect-device-picker")).toHaveAttribute(
      "aria-label",
      /\(this device\)$/,
      { timeout: 10_000 },
    );
    await expect(pageA.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "true");
    await pageA.getByTestId("player-eternal").click();
    await expect(pageA.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "false");
    await expect(pageB.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "false", {
      timeout: 10_000,
    });

    expect(errorsA).toEqual([]);
    expect(errorsB).toEqual([]);
  } finally {
    await contextA.close();
    await contextB.close();
  }
});

test("closing the active tab leaves a resumable session in the other browser", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const contextA = await browser.newContext({ baseURL: origin() });
  const contextB = await browser.newContext({ baseURL: origin() });
  const pageA = await contextA.newPage();
  const pageB = await contextB.newPage();
  const errorsA = watchErrors(pageA);
  const errorsB = watchErrors(pageB);
  try {
    await login(pageA);
    await login(pageB);
    await waitForPicker(pageA);
    await waitForPicker(pageB);
    const idB = await deviceId(pageB);
    const tracks = orderedTracks(await fetchLibrary(pageA));
    const playlistId = await createPlaylist(
      pageA,
      `Connect close e2e ${Date.now()}`,
      tracks.map((track) => track.id),
    );
    await pageA.goto(`/playlists/${playlistId}`);
    await expect(pageA.getByTestId("playlist-item").first()).toBeVisible({ timeout: 15_000 });
    await pageA.getByRole("button", { name: "Play Night" }).click();
    await expect(pageA.getByTestId("player-title")).toHaveText("Night");
    await expect(pageA.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause");
    await expect(pageB.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause", {
      timeout: 10_000,
    });
    await expect(pageB.getByTestId("connect-device-picker")).toHaveAttribute(
      "aria-label",
      /^Playing on /,
      { timeout: 10_000 },
    );
    const titles = tracks.map((track) => track.title);

    await pageA.close();

    await expect(pageB.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Play", {
      timeout: 10_000,
    });
    const stoppedTitle = await pageB.getByTestId("player-title").innerText();
    expect(titles).toContain(stoppedTitle);
    const stopped = Number(await pageB.getByTestId("player-seek").getAttribute("aria-valuenow"));
    await pageB.waitForTimeout(400);
    expect(Number(await pageB.getByTestId("player-seek").getAttribute("aria-valuenow"))).toBe(
      stopped,
    );

    await pageB.getByTestId("player-toggle").click();
    await expect(pageB.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause", {
      timeout: 10_000,
    });
    await expect(pageB.getByTestId("connect-device-picker")).toHaveAttribute(
      "aria-label",
      /\(this device\)$/,
      { timeout: 10_000 },
    );
    await expect
      .poll(async () => Number(await pageB.getByTestId("player-seek").getAttribute("aria-valuenow")))
      .toBeGreaterThanOrEqual(1);
    await pageB.getByTestId("connect-device-picker").click();
    const selfItem = pageB.locator(
      `[data-testid="connect-device-item"][data-device-id="${idB}"]`,
    );
    await expect(selfItem).toHaveAttribute("data-active", "");

    expect(errorsA).toEqual([]);
    expect(errorsB).toEqual([]);
  } finally {
    await contextA.close();
    await contextB.close();
  }
});

test("playback returns to the first browser when the second one blocks it", async ({ browser }) => {
  test.setTimeout(120_000);
  const contextA = await browser.newContext({ baseURL: origin() });
  const contextB = await browser.newContext({ baseURL: origin() });
  await contextB.addInitScript(() => {
    HTMLMediaElement.prototype.play = () => Promise.reject(new DOMException("blocked", "NotAllowedError"));
  });
  const pageA = await contextA.newPage();
  const pageB = await contextB.newPage();
  try {
    await login(pageA);
    await login(pageB);
    await waitForPicker(pageA);
    await waitForPicker(pageB);
    const tracks = orderedTracks(await fetchLibrary(pageA));
    const playlistId = await createPlaylist(
      pageA,
      `Connect blocked e2e ${Date.now()}`,
      tracks.map((track) => track.id),
    );
    await pageA.goto(`/playlists/${playlistId}`);
    await pageA.getByRole("button", { name: "Play Night" }).click();
    await expect(pageB.getByTestId("player-title")).toHaveText("Night");
    await pageA.getByTestId("connect-device-picker").click();
    await pageA
      .locator(`[data-testid="connect-device-item"][data-device-id="${await deviceId(pageB)}"]`)
      .click();
    await expect(pageA.getByText("couldn't start playing")).toBeVisible();
    await expect(pageB.getByText("Your browser blocked playback")).toBeVisible();
    await expect(pageA.getByTestId("connect-device-picker")).toHaveAttribute("aria-label", /\(this device\)$/);
    await expect(pageA.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause");
  } finally {
    await contextA.close();
    await contextB.close();
  }
});
