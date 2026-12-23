import { expect, test, type Locator, type Page } from "@playwright/test";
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

const HOLD_MS = 400;

async function pageSettled(page: Page): Promise<void> {
  await expect(page).toHaveURL(/\/search$/);
  await page.waitForFunction(() => !document.documentElement.matches(":active-view-transition"));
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
    if (text.includes("404 (Not Found)") && url.includes("/lyrics")) return;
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
  await expect(page.locator('[data-slot="sidebar"], [data-slot="nav-rail"]')).toBeVisible();
}

async function loginPhone(page: Page): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  const sync = page.waitForResponse(
    (response) => response.url().includes("/api/v1/sync") && response.ok(),
  );
  await page.getByRole("button", { name: "Sign in" }).click();
  await sync;
  await expect(page.locator('[data-slot="bottom-tab-bar"]')).toBeVisible();
}

function origin(): string {
  return String(test.info().project.use.baseURL);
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
    data: { name, description: "E2E player mobile" },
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

async function setRepeatOne(page: Page, repeat?: Locator): Promise<void> {
  const button = repeat ?? page.getByTestId("player-repeat").first();
  for (let attempt = 0; attempt < 4; attempt += 1) {
    if ((await button.getAttribute("aria-label")) === "Repeat: one") break;
    await button.click();
    await page.waitForTimeout(150);
  }
  await expect(button).toHaveAttribute("aria-label", "Repeat: one");
}

async function startNight(page: Page): Promise<void> {
  const tracks = orderedTracks(await fetchLibrary(page));
  expect(tracks.length).toBeGreaterThanOrEqual(4);
  const playlistId = await createPlaylist(
    page,
    `Player mobile e2e ${Date.now()}`,
    tracks.map((track) => track.id),
  );
  await page.goto(`/playlists/${playlistId}`);
  const items = page.getByTestId("playlist-item");
  await expect(items.first()).toBeVisible({ timeout: 15_000 });
  await page.getByRole("button", { name: "Play Night" }).click();
  await expect(page.getByTestId("player-title").first()).toHaveText("Night");
}

test("compact bar in a narrow container: tap opens, swipe left is next, swipe up opens, toggle stays", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors = watchErrors(page);
  await login(page);
  await startNight(page);
  await setRepeatOne(page);

  const bar = page.getByTestId("player-bar-component");
  const narrow = async (): Promise<void> => {
    await expect(page.locator('[data-slot="player-bar"]')).toBeVisible();
    await page.evaluate(() => {
      const footer = document.querySelector('[data-slot="player-bar"]') as HTMLElement | null;
      if (footer !== null) footer.style.width = "400px";
    });
    await expect(bar).toHaveAttribute("data-compact", "true", { timeout: 15_000 });
  };
  await narrow();
  await expect(page.getByTestId("player-progress-line")).toBeVisible();
  await expect(page.getByTestId("player-title")).toHaveText("Night");

  const box = await bar.boundingBox();
  expect(box).not.toBeNull();
  if (box === null) return;

  await page.mouse.click(box.x + 120, box.y + box.height - 12);
  await expect(page).toHaveURL(/\/now-playing$/);
  await page.getByTestId("now-playing-back").click();
  await expect(page).toHaveURL(/\/playlists\//);
  await expect(page.getByTestId("now-playing")).toHaveCount(0);
  await narrow();

  const boxAgain = await bar.boundingBox();
  expect(boxAgain).not.toBeNull();
  if (boxAgain === null) return;
  await page.mouse.move(boxAgain.x + 200, boxAgain.y + boxAgain.height / 2);
  await page.mouse.down();
  await page.mouse.move(boxAgain.x + 110, boxAgain.y + boxAgain.height / 2, { steps: 8 });
  await page.mouse.up();
  await expect(page.getByTestId("player-title")).toHaveText("Morning", { timeout: 15_000 });
  await expect(page).toHaveURL(/\/playlists\//);

  const boxThird = await bar.boundingBox();
  expect(boxThird).not.toBeNull();
  if (boxThird === null) return;
  await page.mouse.move(boxThird.x + 200, boxThird.y + boxThird.height / 2);
  await page.mouse.down();
  await page.mouse.move(boxThird.x + 200, boxThird.y + boxThird.height / 2 - 70, { steps: 8 });
  await page.mouse.up();
  await expect(page).toHaveURL(/\/now-playing$/);
  await page.getByTestId("now-playing-back").click();
  await expect(page).toHaveURL(/\/playlists\//);
  await expect(page.getByTestId("now-playing")).toHaveCount(0);
  await narrow();

  const toggle = page.getByTestId("player-toggle");
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-label", "Play");
  await expect(page).toHaveURL(/\/playlists\//);

  await page.evaluate(() => {
    const footer = document.querySelector('[data-slot="player-bar"]') as HTMLElement | null;
    if (footer !== null) footer.style.width = "";
  });
  await expect(bar).not.toHaveAttribute("data-compact", "true", { timeout: 15_000 });
  await expect(page.getByTestId("player-seek")).toBeVisible();

  expect(errors).toEqual([]);
});

test("phone full player: art, bottom controls, toggles, seek, full-screen queue and device picker", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const context = await browser.newContext({
    baseURL: origin(),
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await loginPhone(page);
    await startNight(page);
    await page.evaluate(() => {
      history.pushState({}, "", "/now-playing");
      window.dispatchEvent(new PopStateEvent("popstate"));
    });
    const nowPlaying = page.getByTestId("now-playing");
    await expect(nowPlaying).toBeVisible();
    await expect(nowPlaying.getByTestId("now-playing-title")).toHaveText("Night");
    await setRepeatOne(page, nowPlaying.getByTestId("player-repeat"));

    const stage = nowPlaying.getByTestId("now-playing-stage");
    await expect(stage.getByRole("img", { name: "Night" })).toBeVisible();
    await expect(nowPlaying.getByTestId("lyrics-panel")).toHaveCount(0);

    const toggle = nowPlaying.getByTestId("player-toggle");
    await expect(toggle).toHaveAttribute("aria-label", "Pause");
    const toggleBox = await toggle.boundingBox();
    expect(toggleBox).not.toBeNull();
    if (toggleBox === null) return;
    expect(toggleBox.y + toggleBox.height).toBeGreaterThan(700);

    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-label", "Play");
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-label", "Pause");

    const seek = nowPlaying.getByTestId("player-seek");
    const seekBox = await seek.boundingBox();
    expect(seekBox).not.toBeNull();
    if (seekBox === null) return;
    const seekY = seekBox.y + seekBox.height / 2;
    await page.mouse.move(seekBox.x + seekBox.width * 0.15, seekY);
    await page.mouse.down();
    await page.mouse.move(seekBox.x + seekBox.width * 0.6, seekY, { steps: 8 });
    await page.mouse.up();
    await expect
      .poll(async () => Number(await seek.getAttribute("aria-valuenow")), { timeout: 15_000 })
      .toBeGreaterThanOrEqual(1);

    await nowPlaying.getByTestId("player-next").click();
    await expect(nowPlaying.getByTestId("now-playing-title")).toHaveText("Morning");

    const lyricsToggle = nowPlaying.getByTestId("now-playing-lyrics");
    const eternalToggle = nowPlaying.getByTestId("now-playing-eternal");
    const eternalMode = nowPlaying.getByTestId("player-eternal");
    await expect(lyricsToggle).toBeVisible();
    await expect(eternalToggle).toBeVisible();
    await expect(nowPlaying.getByTestId("player-shuffle")).toBeVisible();
    await expect(nowPlaying.getByTestId("player-repeat")).toBeVisible();
    await expect(eternalMode).toBeVisible();
    await expect(eternalMode).toHaveAttribute("aria-pressed", "false");

    await expect(lyricsToggle).toHaveAttribute("aria-pressed", "false");
    await lyricsToggle.click();
    await expect(lyricsToggle).toHaveAttribute("aria-pressed", "true");
    await expect(nowPlaying.getByTestId("lyrics-panel")).toBeVisible();
    await expect(stage.getByRole("img")).toHaveCount(0);

    await eternalToggle.click();
    await expect(eternalToggle).toHaveAttribute("aria-pressed", "true");
    await expect(lyricsToggle).toHaveAttribute("aria-pressed", "false");
    await expect(nowPlaying.getByTestId("lyrics-panel")).toHaveCount(0);
    await expect(nowPlaying.getByTestId("eternal-panel")).toBeVisible();
    await expect(eternalMode).toHaveAttribute("aria-pressed", "false");
    await eternalToggle.click();
    await expect(eternalToggle).toHaveAttribute("aria-pressed", "false");
    await expect(nowPlaying.getByTestId("eternal-panel")).toHaveCount(0);
    await expect(stage.locator('img, [data-slot="cover-fallback"]').first()).toBeVisible();
    await expect(eternalMode).toHaveAttribute("aria-pressed", "false");

    await eternalMode.click();
    await expect(eternalMode).toHaveAttribute("aria-pressed", "true");
    await expect(eternalToggle).toHaveAttribute("aria-pressed", "false");
    await eternalMode.click();
    await expect(eternalMode).toHaveAttribute("aria-pressed", "false");

    const picker = nowPlaying.getByTestId("connect-device-picker");
    await expect(picker).toBeVisible({ timeout: 15_000 });
    await picker.click();
    await expect(page.getByTestId("connect-device-item").first()).toBeVisible({
      timeout: 10_000,
    });
    await page.keyboard.press("Escape");

    await nowPlaying.getByRole("button", { name: "Queue", exact: true }).click();
    const queue = page.getByTestId("queue-panel");
    await expect(queue).toBeVisible();
    const queueBox = await queue.boundingBox();
    expect(queueBox).not.toBeNull();
    if (queueBox === null) return;
    expect(queueBox.height).toBeGreaterThan(850);
    expect(queueBox.width).toBeGreaterThan(400);
    await expect(nowPlaying.getByTestId("player-toggle")).toHaveCount(0);
    await expect(nowPlaying.getByTestId("player-eternal")).toHaveCount(0);
    await expect(queue.getByTestId("queue-current")).toContainText("Morning");

    const duskRow = queue.getByTestId("queue-item").filter({ hasText: "Dusk" });
    await duskRow.click({ button: "right" });
    await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toBeVisible();
    await expect(page.getByRole("menuitem", { name: "Remove from queue" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menuitem", { name: "Remove from queue" })).toHaveCount(0);

    const session = await context.newCDPSession(page);
    const headerTitle = queue.locator("p").filter({ hasText: "Queue" }).first();
    const headerBox = await headerTitle.boundingBox();
    expect(headerBox).not.toBeNull();
    if (headerBox === null) return;
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [
        { x: headerBox.x + headerBox.width / 2, y: headerBox.y + headerBox.height / 2, id: 8 },
      ],
    });
    await page.waitForTimeout(650);
    await expect(page.getByRole("menuitem", { name: "Remove from queue" })).toHaveCount(0);
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

    const dawnRow = queue.getByTestId("queue-item").filter({ hasText: "Dawn" });
    const dawnBox = await dawnRow.boundingBox();
    expect(dawnBox).not.toBeNull();
    if (dawnBox === null) return;
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [
        { x: dawnBox.x + dawnBox.width / 2, y: dawnBox.y + dawnBox.height / 2, id: 9 },
      ],
    });
    await page.waitForTimeout(HOLD_MS);
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect(page.getByRole("menuitem", { name: "Remove from queue" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menuitem", { name: "Remove from queue" })).toHaveCount(0);

    const eveningRow = queue.getByTestId("queue-item").filter({ hasText: "Evening" });
    const rowBox = await eveningRow.boundingBox();
    expect(rowBox).not.toBeNull();
    if (rowBox === null) return;
    const y = rowBox.y + rowBox.height / 2;
    const startX = rowBox.x + rowBox.width * 0.8;
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: startX, y, id: 1 }],
    });
    for (let step = 1; step <= 8; step += 1) {
      await session.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x: startX - (130 * step) / 8, y, id: 1 }],
      });
    }
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect(eveningRow).toHaveCount(0);
    await expect
      .poll(() =>
        queue.getByTestId("queue-item").locator("p.font-medium").allTextContents(),
      )
      .not.toContain("Evening");

    const morningRow = queue.getByTestId("queue-item").filter({ hasText: "Morning" });
    const noonRow = queue.getByTestId("queue-item").filter({ hasText: "Noon" });
    const gripBox = await morningRow.boundingBox();
    const targetBox = await noonRow.boundingBox();
    expect(gripBox).not.toBeNull();
    expect(targetBox).not.toBeNull();
    if (gripBox === null || targetBox === null) return;
    const gripX = gripBox.x + gripBox.width / 2;
    const gripY = gripBox.y + gripBox.height / 2;
    const targetY = targetBox.y + targetBox.height - 4;
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: gripX, y: gripY, id: 2 }],
    });
    await page.waitForTimeout(HOLD_MS);
    for (let step = 1; step <= 10; step += 1) {
      await session.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x: gripX, y: gripY + ((targetY - gripY) * step) / 10, id: 2 }],
      });
    }
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect
      .poll(() =>
        queue.getByTestId("queue-item").locator("p.font-medium").allTextContents(),
      )
      .toEqual(["Night", "Noon", "Morning", "Dawn", "Dusk"]);
    await expect(queue.getByTestId("queue-current")).toContainText("Morning");

    await noonRow.click();
    await expect(queue.getByTestId("queue-current")).toContainText("Noon", {
      timeout: 15_000,
    });

    await queue.getByTestId("queue-back").click();
    await expect(queue).toHaveCount(0);
    await expect(nowPlaying.getByTestId("now-playing-title")).toHaveText("Noon");
    await expect(nowPlaying.getByTestId("player-toggle")).toBeVisible();

    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("phone full player slides over the page and follows a pull down", async ({ browser }) => {
  const context = await browser.newContext({
    baseURL: origin(),
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await loginPhone(page);
    await startNight(page);
    const pageUrl = page.url();
    const sheet = page.getByTestId("now-playing");
    const sheetTop = async () => Math.round((await sheet.boundingBox())?.y ?? -1);
    const row = page.getByTestId("playlist-item").first();
    await row.evaluate((element) => element.setAttribute("data-kept", "true"));

    await page.getByTestId("player-cover").tap();
    await expect(page).toHaveURL(/\/now-playing$/);
    await expect.poll(sheetTop).toBe(0);
    await expect(row).toHaveAttribute("data-kept", "true");

    const session = await context.newCDPSession(page);
    const touch = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) =>
      session.send("Input.dispatchTouchEvent", {
        type,
        touchPoints: y === undefined ? [] : [{ x: 206, y, id: 1 }],
      });

    await touch("touchStart", 300);
    await touch("touchMove", 340);
    await touch("touchMove", 360);
    await expect.poll(sheetTop).toBe(60);
    await page.waitForTimeout(400);
    await touch("touchMove", 350);
    await touch("touchEnd");
    await expect.poll(sheetTop).toBe(0);
    await expect(page).toHaveURL(/\/now-playing$/);

    await touch("touchStart", 300);
    await touch("touchMove", 400);
    await touch("touchMove", 500);
    await expect.poll(sheetTop).toBe(200);
    await page.waitForTimeout(200);
    await touch("touchEnd");
    await expect(sheet).toHaveCount(0);
    await expect(page).toHaveURL(pageUrl);
    await expect(row).toHaveAttribute("data-kept", "true");

    await page.getByTestId("player-cover").tap();
    await expect.poll(sheetTop).toBe(0);
    await page.keyboard.press("Control+k");
    await expect(page.getByRole("combobox")).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("combobox")).toHaveCount(0);
    await expect(sheet).toBeVisible();
    await expect.poll(() => page.evaluate(() => history.state.mukkeOverlay)).toBeUndefined();

    await page.goBack();
    await expect(sheet).toHaveCount(0);
    await page.goForward();
    await expect(sheet).toBeVisible();
    await sheet.getByRole("link").last().click();
    await expect(sheet).toHaveCount(0);
    await expect(page).toHaveURL(/\/albums\//);

    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("swiping search results fills the queue", async ({ browser }) => {
  const context = await browser.newContext({
    baseURL: origin(),
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await loginPhone(page);
    await startNight(page);
    const session = await context.newCDPSession(page);
    const swipe = async (row: Locator, distance: number) => {
      const box = await row.boundingBox();
      if (box === null) throw new Error("the row is not visible");
      await page.waitForTimeout(HOLD_MS);
      const x = box.x + box.width / 2;
      const y = box.y + box.height / 2;
      await session.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y, id: 1 }] });
      for (let step = 1; step <= 6; step += 1) {
        await session.send("Input.dispatchTouchEvent", {
          type: "touchMove",
          touchPoints: [{ x: x + (distance * step) / 6, y, id: 1 }],
        });
      }
      await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    };
    await page.getByRole("link", { name: "Search", exact: true }).tap();
    await pageSettled(page);
    const search = async (query: string) => {
      await page.getByTestId("search-input").fill(query);
      await expect(page.getByTestId("search-top-result")).toContainText(query);
    };

    await search("Dusk");
    await swipe(page.getByTestId("search-top-result"), 40);
    await expect(page.getByText("Playing next")).toHaveCount(0);
    await swipe(page.getByTestId("search-top-result"), 130);
    await expect(page.getByText("Playing next")).toBeVisible();
    await search("Dawn");
    await swipe(page.getByTestId("search-top-result"), -130);
    await expect(page.getByText("Added to queue")).toBeVisible();

    await page.getByTestId("player-cover").click();
    await page.getByTestId("now-playing-queue").click();
    const titles = page.getByTestId("queue-item").locator("p.font-medium");
    await expect(titles).toHaveCount(8);
    const order = await titles.allTextContents();
    expect(order[order.indexOf("Night") + 1]).toBe("Dusk");
    expect(order.at(-1)).toBe("Dawn");
    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("holding a song and dragging it reorders the queue", async ({ browser }) => {
  test.setTimeout(180_000);
  const context = await browser.newContext({
    baseURL: origin(),
    viewport: { width: 1280, height: 800 },
    hasTouch: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await login(page);
    await startNight(page);
    await setRepeatOne(page);
    await page.getByTestId("deck-queue").click();
    const panel = page.locator('[data-slot="right-panel"]');
    await expect(panel).toBeVisible();
    await panel.getByRole("button", { name: "Queue", exact: true }).click();
    const queue = page.getByTestId("queue-panel");
    await expect(queue).toBeVisible();
    const titles = async () =>
      queue
        .getByTestId("queue-item")
        .locator("p.font-medium")
        .allTextContents();
    await expect.poll(titles).toEqual(["Morning", "Evening", "Noon", "Dawn", "Dusk"]);

    const items = queue.getByTestId("queue-item");
    const gripBox = await items.first().boundingBox();
    const targetBox = await items.nth(1).boundingBox();
    expect(gripBox).not.toBeNull();
    expect(targetBox).not.toBeNull();
    if (gripBox === null || targetBox === null) return;

    const session = await context.newCDPSession(page);
    const startX = gripBox.x + gripBox.width / 2;
    const startY = gripBox.y + gripBox.height / 2;
    const endX = targetBox.x + 80;
    const endY = targetBox.y + targetBox.height - 4;
    await session.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: startX, y: startY, id: 1 }],
    });
    await page.waitForTimeout(HOLD_MS);
    for (let step = 1; step <= 10; step += 1) {
      await session.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [
          {
            x: startX + ((endX - startX) * step) / 10,
            y: startY + ((endY - startY) * step) / 10,
            id: 1,
          },
        ],
      });
    }
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

    await expect
      .poll(titles, { timeout: 15_000 })
      .toEqual(["Evening", "Morning", "Noon", "Dawn", "Dusk"]);

    await items.filter({ hasText: "Noon" }).first().click();
    await expect(queue.getByTestId("queue-current")).toContainText("Noon", {
      timeout: 15_000,
    });

    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("fold inner viewport: wide bar and side-by-side full player", async ({ browser }) => {
  test.setTimeout(180_000);
  const context = await browser.newContext({
    baseURL: origin(),
    viewport: { width: 840, height: 880 },
    hasTouch: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await login(page);
    await expect(page.locator('[data-slot="nav-rail"]')).toBeVisible();
    await startNight(page);
    await setRepeatOne(page);

    const bar = page.getByTestId("player-bar-component");
    await expect(bar).toBeVisible();
    await expect(page.getByTestId("player-seek")).toBeVisible();
    await expect(page.getByTestId("player-shuffle")).toBeVisible();

    await page.getByTestId("player-cover").first().click();
    await expect(page).toHaveURL(/\/now-playing$/);
    const nowPlaying = page.getByTestId("now-playing");
    await expect(nowPlaying.getByTestId("now-playing-title")).toHaveText("Night");
    await expect(nowPlaying.getByTestId("player-toggle")).toBeVisible();

    const sections = nowPlaying.locator("section");
    const coverBox = await sections.nth(0).boundingBox();
    const panelBox = await sections.nth(2).boundingBox();
    expect(coverBox).not.toBeNull();
    expect(panelBox).not.toBeNull();
    if (coverBox === null || panelBox === null) return;
    expect(panelBox.x).toBeGreaterThan(coverBox.x + coverBox.width * 0.5);

    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});
