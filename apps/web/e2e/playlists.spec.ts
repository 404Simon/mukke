import { expect, test, type Browser, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: { title?: string; name?: string };
}

interface LibraryItem {
  id: string;
  title: string;
}

async function login(page: Page, waitForSync = false): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  const sync = waitForSync
    ? page.waitForResponse(
        (response) => response.url().includes("/api/v1/sync") && response.ok(),
      )
    : null;
  await page.getByRole("button", { name: "Sign in" }).click();
  if (sync !== null) await sync;
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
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
    errors.push(text);
  });
  return errors;
}

async function fetchLibrary(page: Page): Promise<{
  tracks: LibraryItem[];
  albums: LibraryItem[];
  artists: LibraryItem[];
}> {
  const response = await page.request.get("/api/v1/sync?since=0&limit=5000");
  expect(response.ok()).toBe(true);
  const body = (await response.json()) as { changes: SyncChange[] };
  const tracks = body.changes
    .filter((change) => change.entity === "track" && change.op === "upsert")
    .map((change) => ({ id: change.id, title: change.data?.title ?? "" }))
    .sort((a, b) => a.title.localeCompare(b.title));
  const albums = body.changes
    .filter((change) => change.entity === "album" && change.op === "upsert")
    .map((change) => ({ id: change.id, title: change.data?.title ?? "" }))
    .sort((a, b) => a.title.localeCompare(b.title));
  const artists = body.changes
    .filter((change) => change.entity === "artist" && change.op === "upsert")
    .map((change) => ({ id: change.id, title: change.data?.name ?? "" }))
    .sort((a, b) => a.title.localeCompare(b.title));
  return { tracks, albums, artists };
}

function sidebar(page: Page) {
  return page.locator('[data-slot="sidebar"]');
}

async function createPlaylist(page: Page, name: string): Promise<string> {
  await sidebar(page).getByRole("button", { name: "New playlist" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Name").fill(name);
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/playlists") &&
      response.request().method() === "POST",
  );
  await dialog.getByRole("button", { name: "Create" }).click();
  const response = await created;
  expect(response.ok()).toBe(true);
  await expect(page).toHaveURL(/\/playlists\/[0-9a-f-]+$/);
  await expect(page.getByLabel("Playlist name")).toHaveValue(name);
  return page.url().split("/").pop() ?? "";
}

async function dropTracksOnSidebar(
  page: Page,
  playlistName: string,
  trackIds: string[],
): Promise<void> {
  await page.evaluate(
    ({ name, ids }) => {
      const link = Array.from(
        document.querySelectorAll<HTMLElement>('[data-testid="sidebar-playlist"]'),
      ).find((element) => element.getAttribute("aria-label") === name);
      if (link === undefined) throw new Error(`playlist link ${name} not found`);
      const data = new DataTransfer();
      data.setData("application/x-mukke-tracks", JSON.stringify(ids));
      link.dispatchEvent(
        new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: data }),
      );
      link.dispatchEvent(
        new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: data }),
      );
    },
    { name: playlistName, ids: trackIds },
  );
}

async function rowTitles(page: Page): Promise<string[]> {
  return page.getByTestId("playlist-item").locator("p.font-medium").allTextContents();
}

test("create, rename, add, reorder, remove and delete a playlist", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  expect(library.tracks.length).toBeGreaterThanOrEqual(3);
  const chosen = library.tracks.slice(0, 3);
  const name = `Road trip ${Date.now()}`;
  const renamed = `${name} renamed`;

  const playlistId = await createPlaylist(page, name);
  expect(playlistId.length).toBeGreaterThan(0);

  const nameInput = page.getByLabel("Playlist name");
  const patch = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/playlists/${playlistId}`) &&
      response.request().method() === "PATCH",
  );
  await nameInput.fill(renamed);
  await nameInput.press("Enter");
  expect((await patch).ok()).toBe(true);
  await expect(nameInput).toHaveValue(renamed);

  const add = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/playlists/${playlistId}/items`) &&
      response.request().method() === "POST" &&
      response.url().endsWith("/items"),
  );
  await dropTracksOnSidebar(
    page,
    renamed,
    chosen.map((track) => track.id),
  );
  expect((await add).ok()).toBe(true);
  const expectedOrder = chosen.map((track) => track.title);
  await expect(page.getByTestId("playlist-item")).toHaveCount(3);
  await expect.poll(() => rowTitles(page)).toEqual(expectedOrder);

  const rows = page.getByTestId("playlist-item");
  const move = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/playlists/${playlistId}/items/move`) &&
      response.request().method() === "POST",
  );
  await rows
    .nth(2)
    .dragTo(rows.nth(0), { targetPosition: { x: 40, y: 4 } });
  expect((await move).ok()).toBe(true);
  const movedOrder = [expectedOrder[2], expectedOrder[0], expectedOrder[1]];
  await expect.poll(() => rowTitles(page)).toEqual(movedOrder);

  await rows.nth(0).hover();
  await rows.nth(0).getByTestId("playlist-select").click();
  await rows.nth(1).getByTestId("playlist-select").click();
  await expect(page.getByText("2 selected")).toBeVisible();
  const remove = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/playlists/${playlistId}/items/remove`) &&
      response.request().method() === "POST",
  );
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  expect((await remove).ok()).toBe(true);
  await expect(page.getByTestId("playlist-item")).toHaveCount(1);
  await expect.poll(() => rowTitles(page)).toEqual([movedOrder[2]]);

  await page.getByRole("button", { name: "Delete playlist" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  const deleted = page.waitForResponse(
    (response) =>
      response.url().endsWith(`/api/v1/playlists/${playlistId}`) &&
      response.request().method() === "DELETE",
  );
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  expect((await deleted).ok()).toBe(true);
  await expect(page).toHaveURL(/\/playlists\/?$/);
  await expect(sidebar(page).getByRole("link", { name: renamed, exact: true })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("like and unlike tracks, albums and artists", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const [first, second] = library.tracks;
  const album = library.albums[0];
  const artist = library.artists[0];
  expect(first).toBeDefined();
  expect(second).toBeDefined();
  expect(album).toBeDefined();
  expect(artist).toBeDefined();
  const name = `Liked ${Date.now()}`;
  const playlistId = await createPlaylist(page, name);
  const add = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/playlists/${playlistId}/items`) &&
      response.request().method() === "POST" &&
      response.url().endsWith("/items"),
  );
  await dropTracksOnSidebar(page, name, [first!.id, second!.id]);
  await add;
  const rows = page.getByTestId("playlist-item");
  await expect(rows).toHaveCount(2);

  const like = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/likes/track/${first!.id}`) &&
      response.request().method() === "PUT",
  );
  await rows.nth(0).getByRole("button", { name: `Like ${first!.title}` }).click();
  expect((await like).ok()).toBe(true);
  await expect(
    rows.nth(0).getByRole("button", { name: `Unlike ${first!.title}` }),
  ).toHaveAttribute("aria-pressed", "true");

  await sidebar(page).getByRole("link", { name: "Liked", exact: true }).click();
  await expect(page).toHaveURL(/\/liked$/);
  const likedRow = page.getByTestId("liked-track");
  await expect(likedRow).toHaveCount(1);
  await expect(likedRow).toContainText(first!.title);
  const unlike = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/likes/track/${first!.id}`) &&
      response.request().method() === "DELETE",
  );
  await likedRow.getByRole("button", { name: `Unlike ${first!.title}` }).click();
  expect((await unlike).ok()).toBe(true);
  await expect(likedRow).toHaveCount(0);
  await expect(page.getByText("No liked tracks")).toBeVisible();

  await page.request.put(`/api/v1/likes/album/${album!.id}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.request.put(`/api/v1/likes/artist/${artist!.id}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.reload();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
  await page.getByRole("tab", { name: "Albums" }).click();
  await expect(page.getByTestId("liked-albums")).toContainText(album!.title);
  await page.getByRole("tab", { name: "Artists" }).click();
  await expect(page.getByTestId("liked-artists")).toContainText(artist!.title);

  await page.request.delete(`/api/v1/playlists/${playlistId}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.request.delete(`/api/v1/likes/album/${album!.id}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.request.delete(`/api/v1/likes/artist/${artist!.id}`, {
    headers: { "X-Mukke": "1" },
  });
  expect(errors).toEqual([]);
});

test("add to playlist submenu with new playlist and undo", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const track = library.tracks[0];
  expect(track).toBeDefined();
  const seeded = await page.request.post("/api/v1/plays", {
    headers: { "X-Mukke": "1" },
    data: {
      trackId: track!.id,
      startedAt: Date.now(),
      playedMs: 1000,
      completed: false,
    },
  });
  expect(seeded.status()).toBe(204);
  const existingName = `Target ${Date.now()}`;
  await createPlaylist(page, existingName);
  await sidebar(page).getByRole("link", { name: "History", exact: true }).click();
  await expect(page).toHaveURL(/\/history$/);
  const row = page.getByTestId("history-item").first();
  await expect(row).toContainText(track!.title);
  await row.click({ button: "right", position: { x: 200, y: 28 } });
  const menuTrigger = page.getByRole("menuitem", { name: /Add to playlist/ });
  await expect(menuTrigger).toBeVisible();
  await menuTrigger.hover();
  const targetItem = page.getByRole("menuitem", { name: existingName, exact: true });
  await expect(targetItem).toBeVisible();
  const added = page.waitForResponse(
    (response) =>
      response.url().includes("/api/v1/playlists/") &&
      response.url().endsWith("/items") &&
      response.request().method() === "POST",
  );
  await targetItem.click();
  expect((await added).ok()).toBe(true);
  const toast = page.locator('[data-slot="toast"]').filter({ hasText: `Added 1 track to ${existingName}` });
  await expect(toast).toBeVisible();
  const removed = page.waitForResponse(
    (response) =>
      response.url().includes("/api/v1/playlists/") &&
      response.url().endsWith("/items/remove") &&
      response.request().method() === "POST",
  );
  await toast.getByRole("button", { name: "Undo" }).click();
  expect((await removed).ok()).toBe(true);

  await row.click({ button: "right", position: { x: 200, y: 28 } });
  await page.getByRole("menuitem", { name: /Add to playlist/ }).hover();
  await page.getByRole("menuitem", { name: "New playlist" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  const newName = `Submenu ${Date.now()}`;
  await dialog.getByLabel("Name").fill(newName);
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/playlists") &&
      response.request().method() === "POST",
  );
  const itemsAdded = page.waitForResponse(
    (response) =>
      response.url().includes("/api/v1/playlists/") &&
      response.url().endsWith("/items") &&
      response.request().method() === "POST",
  );
  await dialog.getByRole("button", { name: "Create" }).click();
  expect((await created).ok()).toBe(true);
  expect((await itemsAdded).ok()).toBe(true);
  const newToast = page.locator('[data-slot="toast"]').filter({ hasText: `Added 1 track to ${newName}` });
  await expect(newToast).toBeVisible();
  const deleted = page.waitForResponse(
    (response) =>
      response.url().includes("/api/v1/playlists/") &&
      response.request().method() === "DELETE",
  );
  await newToast.getByRole("button", { name: "Undo" }).click();
  expect((await deleted).ok()).toBe(true);
  await expect(sidebar(page).getByRole("link", { name: newName, exact: true })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("history grouped by day, infinite scroll and stats tabs", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const track = library.tracks[0];
  expect(track).toBeDefined();
  const now = Date.now();
  const day = 86_400_000;
  const plays = [
    { startedAt: now, playedMs: 1000, completed: true },
    { startedAt: now - 2000, playedMs: 1000, completed: false },
    { startedAt: now - day, playedMs: 1000, completed: true },
  ];
  for (const play of plays) {
    const response = await page.request.post("/api/v1/plays", {
      headers: { "X-Mukke": "1" },
      data: { trackId: track!.id, ...play },
    });
    expect(response.status()).toBe(204);
  }
  const extra: number[] = [];
  for (let i = 0; i < 105; i += 1) {
    extra.push(now - 5 * day - i * 1000);
  }
  for (const startedAt of extra) {
    const response = await page.request.post("/api/v1/plays", {
      headers: { "X-Mukke": "1" },
      data: { trackId: track!.id, startedAt, playedMs: 1000, completed: false },
    });
    expect(response.status()).toBe(204);
  }
  const historyRequests: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/api/v1/history")) historyRequests.push(request.url());
  });
  await page.goto("/history");
  await expect(page.getByTestId("history-item").first()).toContainText(track!.title);
  await expect(page.getByTestId("history-day").first()).toHaveText("Today");
  const yesterday = page.getByText("Yesterday");
  await page.getByTestId("history-item").first().hover();
  for (let step = 0; step < 40 && !(await yesterday.isVisible()); step += 1) {
    await page.mouse.wheel(0, 400);
  }
  await expect(yesterday).toBeVisible();
  expect(historyRequests.length).toBeGreaterThanOrEqual(1);
  await page.getByTestId("history-list").evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect
    .poll(() => historyRequests.some((url) => url.includes("before=")))
    .toBe(true);

  await page.getByRole("tab", { name: "Stats" }).click();
  await expect(page.getByRole("heading", { name: "Top tracks" })).toBeVisible();
  const songs = page.getByRole("table", { name: "Your songs" });
  await expect(songs.getByRole("rowheader")).toHaveText(["24 hours", "7 days", "30 days", "90 days", "Year"]);
  await expect(songs.getByRole("row", { name: "24 hours" }).getByRole("cell").nth(1)).toHaveText(/^[1-9]\d*\([\d.]+ [KMG]?B\)$/);
  await expect(page.getByText(track!.title).first()).toBeVisible();
  await page.getByTestId("stats-range-all").click();
  await expect(page.getByRole("heading", { name: "Top albums" })).toBeVisible();
  await expect(page.getByText("No plays yet", { exact: true })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("playlists, likes and history are hidden for guests", async ({ page, request }) => {
  const errors = watchErrors(page);
  const loginResponse = await request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, deviceName: "e2e admin", client: "desktop" },
  });
  expect(loginResponse.ok()).toBe(true);
  const { token } = (await loginResponse.json()) as { token: string };
  const pinResponse = await request.post("/api/v1/admin/guest-pins", {
    headers: { Authorization: `Bearer ${token}`, "X-Mukke": "1" },
    data: { label: "e2e playlists guest" },
  });
  expect(pinResponse.ok()).toBe(true);
  const { pin } = (await pinResponse.json()) as { pin: string };
  await page.goto("/guest");
  for (const digit of pin) {
    await page.getByRole("button", { name: digit, exact: true }).click();
  }
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator('section[aria-label="Your playlists"]')).toHaveCount(0);
  await expect(sidebar(page).getByRole("link", { name: "Liked", exact: true })).toHaveCount(0);
  await page.keyboard.press("Control+k");
  const search = page.getByLabel("Search library, playlists and commands");
  await expect(search).toBeVisible();
  await search.fill("new playlist");
  await expect(page.getByRole("option", { name: /New playlist/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(search).toHaveCount(0);
  await page.goto("/liked");
  await expect(page.getByText("Not available for guests")).toBeVisible();
  await page.goto("/history");
  await expect(page.getByText("Not available for guests")).toBeVisible();
  await page.goto("/playlists");
  await expect(page.getByText("Not available for guests")).toBeVisible();
  expect(errors).toEqual([]);
});

test("two browsers logged in as the same user sync playlist changes within 1 s", async ({
  browser,
}) => {
  const baseURL = test.info().project.use.baseURL;
  const contextB = await browser.newContext({ baseURL });
  const pageA = await (async () => {
    const context = await browser.newContext({ baseURL });
    const created = await context.newPage();
    return { context, page: created };
  })();
  const pageB = await contextB.newPage();
  const errorsA = watchErrors(pageA.page);
  const errorsB = watchErrors(pageB);
  try {
    await login(pageA.page, true);
    await login(pageB, true);
    const library = await fetchLibrary(pageA.page);
    const track = library.tracks[0];
    expect(track).toBeDefined();
    const name = `Sync ${Date.now()}`;
    await sidebar(pageA.page).getByRole("button", { name: "New playlist" }).click();
    const dialog = pageA.page.locator('[data-slot="dialog-content"]');
    await dialog.getByLabel("Name").fill(name);
    const created = pageA.page.waitForResponse(
      (response) =>
        response.url().endsWith("/api/v1/playlists") &&
        response.request().method() === "POST",
    );
    await dialog.getByRole("button", { name: "Create" }).click();
    expect((await created).ok()).toBe(true);
    const startedCreate = Date.now();
    const linkB = sidebar(pageB).getByRole("link", { name, exact: true });
    await expect(linkB).toBeVisible({ timeout: 1500 });
    expect(Date.now() - startedCreate).toBeLessThan(1000);

    await linkB.click();
    await expect(pageB).toHaveURL(/\/playlists\/[0-9a-f-]+$/);
    await expect(pageA.page).toHaveURL(/\/playlists\/[0-9a-f-]+$/);
    const renamed = `${name} renamed`;
    const nameInput = pageA.page.getByLabel("Playlist name");
    const patched = pageA.page.waitForResponse(
      (response) => response.request().method() === "PATCH" && response.ok(),
    );
    await nameInput.fill(renamed);
    await nameInput.press("Enter");
    await patched;
    const startedRename = Date.now();
    await expect(pageB.getByLabel("Playlist name")).toHaveValue(renamed, { timeout: 1500 });
    expect(Date.now() - startedRename).toBeLessThan(1000);

    const added = pageA.page.waitForResponse(
      (response) =>
        response.url().endsWith("/items") && response.request().method() === "POST",
    );
    await dropTracksOnSidebar(pageA.page, renamed, [track!.id]);
    await added;
    const startedAdd = Date.now();
    await expect(pageB.getByTestId("playlist-item")).toHaveCount(1, { timeout: 1500 });
    expect(Date.now() - startedAdd).toBeLessThan(1000);
    await expect(pageB.getByTestId("playlist-item")).toContainText(track!.title);

    await pageA.page.getByRole("button", { name: "Delete playlist" }).click();
    const confirm = pageA.page.locator('[data-slot="dialog-content"]');
    const deleted = pageA.page.waitForResponse(
      (response) =>
        response.url().includes("/api/v1/playlists/") &&
        response.request().method() === "DELETE",
    );
    await confirm.getByRole("button", { name: "Delete", exact: true }).click();
    expect((await deleted).ok()).toBe(true);
    const startedDelete = Date.now();
    await expect(sidebar(pageB).getByRole("link", { name: renamed, exact: true })).toHaveCount(0, {
      timeout: 1500,
    });
    expect(Date.now() - startedDelete).toBeLessThan(1000);
    expect(errorsA).toEqual([]);
    expect(errorsB).toEqual([]);
  } finally {
    await pageA.context.close();
    await contextB.close();
  }
});

async function loginPhone(page: Page): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
}

test("phone: tapping liked, playlist and history rows plays them", async ({ browser }) => {
  const context = await browser.newContext({
    baseURL: test.info().project.use.baseURL,
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  const errors = watchErrors(page);
  let playlistId = "";
  let trackId = "";
  try {
    await loginPhone(page);
    const library = await fetchLibrary(page);
    const first = library.tracks[0]!;
    const second = library.tracks[1]!;
    trackId = first.id;
    expect(second).toBeDefined();

    const like = await page.request.put(`/api/v1/likes/track/${first.id}`, {
      headers: { "X-Mukke": "1" },
    });
    expect(like.ok()).toBe(true);
    await page.goto("/liked");
    const likedRow = page.locator(`[data-testid="liked-track"][data-track-id="${first.id}"]`);
    await expect(likedRow).toBeVisible();
    await expect(
      likedRow.getByRole("button", { name: `Actions for ${first.title}` }),
    ).toBeVisible();
    const likedMedia = page.waitForRequest((request) =>
      request.url().includes(`/api/v1/media/tracks/${first.id}/original`),
    );
    await likedRow.tap();
    await likedMedia;

    const created = await page.request.post("/api/v1/playlists", {
      headers: { "X-Mukke": "1" },
      data: { name: `Phone ${Date.now()}` },
    });
    expect(created.ok()).toBe(true);
    playlistId = ((await created.json()) as { id: string }).id;
    const added = await page.request.post(`/api/v1/playlists/${playlistId}/items`, {
      headers: { "X-Mukke": "1" },
      data: { trackIds: [first.id] },
    });
    expect(added.ok()).toBe(true);
    await page.goto(`/playlists/${playlistId}`);
    const playlistRow = page.getByTestId("playlist-item");
    await expect(playlistRow).toBeVisible();
    await expect(
      playlistRow.getByRole("button", { name: `Actions for ${first.title}` }),
    ).toBeVisible();
    const playlistMedia = page.waitForRequest((request) =>
      request.url().includes(`/api/v1/media/tracks/${first.id}/original`),
    );
    await playlistRow.tap();
    await playlistMedia;
    await playlistRow.getByRole("button", { name: `Actions for ${first.title}` }).tap();
    await page.getByRole("menuitem", { name: "Select", exact: true }).tap();
    await expect(page.getByText("1 selected")).toBeVisible();

    const seeded = await page.request.post("/api/v1/plays", {
      headers: { "X-Mukke": "1" },
      data: { trackId: second.id, startedAt: Date.now(), playedMs: 1000, completed: false },
    });
    expect(seeded.status()).toBe(204);
    await page.goto("/history");
    const historyRow = page.getByTestId("history-item").first();
    await expect(historyRow).toContainText(second.title);
    await expect(
      historyRow.getByRole("button", { name: `Actions for ${second.title}` }),
    ).toBeVisible();
    const historyMedia = page.waitForRequest((request) =>
      request.url().includes(`/api/v1/media/tracks/${second.id}/original`),
    );
    await historyRow.tap();
    await historyMedia;
    expect(errors).toEqual([]);
  } finally {
    if (playlistId.length > 0) {
      await page.request.delete(`/api/v1/playlists/${playlistId}`, {
        headers: { "X-Mukke": "1" },
      });
    }
    if (trackId.length > 0) {
      await page.request.delete(`/api/v1/likes/track/${trackId}`, {
        headers: { "X-Mukke": "1" },
      });
    }
    await context.close();
  }
});

test("history scroll position is restored after navigating away and back", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const track = library.tracks[0]!;
  const now = Date.now();
  for (let i = 0; i < 60; i += 1) {
    const response = await page.request.post("/api/v1/plays", {
      headers: { "X-Mukke": "1" },
      data: { trackId: track.id, startedAt: now - i * 1000, playedMs: 1000, completed: false },
    });
    expect(response.status()).toBe(204);
  }
  await page.goto("/history");
  await expect(page.getByTestId("history-item").first()).toBeVisible();
  await page.getByTestId("history-list").evaluate((element) => {
    element.scrollTop = 900;
  });
  await expect
    .poll(() =>
      page.getByTestId("history-list").evaluate((element) => element.scrollTop > 500),
    )
    .toBe(true);
  await sidebar(page).getByRole("link", { name: "Tracks", exact: true }).click();
  await expect(page).toHaveURL(/\/tracks$/);
  await page.goBack();
  await expect(page).toHaveURL(/\/history$/);
  await expect(page.getByTestId("history-item").first()).toBeVisible();
  await expect
    .poll(() =>
      page.getByTestId("history-list").evaluate((element) => element.scrollTop > 500),
    )
    .toBe(true);
  expect(errors).toEqual([]);
});
