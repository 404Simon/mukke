import { expect, test, type Browser, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface SyncChange {
  entity: string;
  op: string;
  id: string;
  data?: {
    title?: string;
    name?: string;
    albumId?: string;
    artistId?: string;
    artistIds?: string[];
    discNo?: number;
    year?: number;
  };
}

interface LibraryTrack {
  id: string;
  title: string;
  albumId: string;
  artistIds: string[];
  discNo: number;
}

interface LibraryAlbum {
  id: string;
  title: string;
  artistId: string;
}

interface LibraryArtist {
  id: string;
  name: string;
}

interface Library {
  tracks: LibraryTrack[];
  albums: LibraryAlbum[];
  artists: LibraryArtist[];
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

async function login(page: Page, waitForSync = true): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  const sync = waitForSync
    ? page.waitForResponse((response) => response.url().includes("/api/v1/sync") && response.ok())
    : null;
  await page.getByRole("button", { name: "Sign in" }).click();
  if (sync !== null) await sync;
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
}

async function fetchLibrary(page: Page): Promise<Library> {
  const response = await page.request.get("/api/v1/sync?since=0&limit=5000");
  expect(response.ok()).toBe(true);
  const body = (await response.json()) as { changes: SyncChange[] };
  const tracks = body.changes
    .filter((change) => change.entity === "track" && change.op === "upsert")
    .map((change) => ({
      id: change.id,
      title: change.data?.title ?? "",
      albumId: change.data?.albumId ?? "",
      artistIds: change.data?.artistIds ?? [],
      discNo: change.data?.discNo ?? 1,
    }));
  const albums = body.changes
    .filter((change) => change.entity === "album" && change.op === "upsert")
    .map((change) => ({
      id: change.id,
      title: change.data?.title ?? "",
      artistId: change.data?.artistId ?? "",
    }));
  const artists = body.changes
    .filter((change) => change.entity === "artist" && change.op === "upsert")
    .map((change) => ({
      id: change.id,
      name: change.data?.name ?? "",
    }));
  return { tracks, albums, artists };
}

async function seedPlay(page: Page, trackId: string): Promise<void> {
  const response = await page.request.post("/api/v1/plays", {
    headers: { "X-Mukke": "1" },
    data: { trackId, startedAt: Date.now(), playedMs: 1000, completed: false },
  });
  expect(response.status()).toBe(204);
}

test("home shows recent, liked and random albums", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  expect(library.tracks.length).toBeGreaterThan(0);
  expect(library.albums.length).toBeGreaterThan(0);
  const track = library.tracks[0]!;
  const album = library.albums[0]!;
  await seedPlay(page, track.id);
  await page.request.put(`/api/v1/likes/album/${album.id}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.reload();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Home" })).toBeVisible();
  await expect(page.getByTestId("home-recently-added")).toContainText(library.albums[0]!.title);
  await expect(page.getByTestId("home-recently-played")).toContainText(track.title);
  await expect(page.getByTestId("home-liked-albums")).toContainText(album.title);
  await expect(page.getByTestId("home-random-albums")).toContainText(album.title);
  await page.getByTestId("refresh-random-albums").click();
  await expect(page.getByTestId("home-random-albums")).toContainText(album.title);
  await page.request.delete(`/api/v1/likes/album/${album.id}`, {
    headers: { "X-Mukke": "1" },
  });
  expect(errors).toEqual([]);
});

test("open an album, play it and open the artist page", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const album =
    library.albums.find((item) => item.title === "Second Wind") ?? library.albums[0]!;
  const artist = library.artists.find((item) => item.id === album.artistId)!;
  const albumTracks = library.tracks.filter((track) => track.albumId === album.id);
  expect(albumTracks.length).toBeGreaterThan(0);
  const discs = new Set(albumTracks.map((track) => track.discNo));

  await page.goto("/albums");
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
  await page.getByLabel("Sort albums").click();
  await page.getByRole("option", { name: "Year" }).click();
  await page.getByLabel("Sort albums").click();
  await page.getByRole("option", { name: "Title" }).click();
  await page.getByLabel("Filter albums").fill(album.title);
  await expect(page.getByTestId("album-grid")).toContainText(album.title);
  await page.getByLabel("Filter albums").fill("");

  await page.getByTestId("album-card").filter({ hasText: album.title }).locator("a").first().click();
  await expect(page).toHaveURL(new RegExp(`/albums/${album.id}$`));
  await expect(page.getByTestId("album-title")).toHaveText(album.title);
  await expect(page.getByTestId("album-header")).toContainText(artist.name);
  await expect(page.getByTestId("album-header")).toContainText(
    albumTracks.length === 1 ? "1 track" : `${albumTracks.length} tracks`,
  );
  if (discs.size > 1) {
    await expect(page.getByTestId("disc-header")).toHaveCount(discs.size);
  }

  const mediaRequest = page.waitForRequest(
    (request) =>
      request.url().includes(`/api/v1/media/tracks/${albumTracks[0]!.id}/original`),
  );
  await page.getByTestId("album-play").click();
  await mediaRequest;
  await expect(
    page.getByTestId("album-tracks").locator('[data-testid="track-row"][data-current]').first(),
  ).toContainText(albumTracks[0]!.title);

  await page.getByTestId("album-header").getByRole("link", { name: artist.name }).click();
  await expect(page).toHaveURL(new RegExp(`/artists/${artist.id}$`));
  await expect(page.getByTestId("artist-title")).toHaveText(artist.name);
  await expect(page.getByRole("heading", { name: "Albums", exact: true })).toBeVisible();
  await expect(page.getByTestId("artist-tracks")).toContainText(albumTracks[0]!.title);
  expect(errors).toEqual([]);
});

test("tracks table sorts, multi-selects and uses the context menu", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const firstTrack = library.tracks[0]!;
  await page.request.delete(`/api/v1/likes/track/${firstTrack.id}`, {
    headers: { "X-Mukke": "1" },
  });
  await page.goto("/tracks");
  const rows = page.getByTestId("track-row");
  await expect(rows).toHaveCount(library.tracks.length);
  const ascOrder = [...library.tracks].sort((a, b) => a.title.localeCompare(b.title));
  await expect(rows.first()).toContainText(ascOrder[0]!.title);
  await page.getByRole("button", { name: "Sort by title" }).click();
  await expect(rows.first()).toContainText(ascOrder[ascOrder.length - 1]!.title);
  await page.getByRole("button", { name: "Sort by title" }).click();
  await expect(rows.first()).toContainText(ascOrder[0]!.title);

  const playRequest = page.waitForRequest((request) =>
    request.url().includes(`/api/v1/media/tracks/${ascOrder[0]!.id}/original`),
  );
  await rows.nth(0).click({ position: { x: 200, y: 20 } });
  await playRequest;
  await expect(page.getByTestId("selection-bar")).toHaveCount(0);
  await page.keyboard.down("Control");
  await rows.nth(0).click({ position: { x: 200, y: 20 } });
  await expect(page.getByTestId("selection-bar")).toContainText("1 selected");
  await rows.nth(2).click({ position: { x: 200, y: 20 } });
  await page.keyboard.up("Control");
  await expect(page.getByTestId("selection-bar")).toContainText("2 selected");
  await page.keyboard.down("Shift");
  await rows.nth(4).click({ position: { x: 200, y: 20 } });
  await page.keyboard.up("Shift");
  await expect(page.getByTestId("selection-bar")).toContainText("4 selected");

  const like = page.waitForResponse(
    (response) =>
      response.url().includes(`/api/v1/likes/track/${ascOrder[0]!.id}`) &&
      response.request().method() === "PUT",
  );
  await rows.nth(0).click({ button: "right", position: { x: 200, y: 20 } });
  await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Play next" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Add to queue" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /Add to playlist/ })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Go to album" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Go to artist" })).toBeVisible();
  await page.getByRole("menuitem", { name: "Like", exact: true }).click();
  expect((await like).ok()).toBe(true);
  for (const track of library.tracks) {
    const unliked = await page.request.delete(`/api/v1/likes/track/${track.id}`, {
      headers: { "X-Mukke": "1" },
    });
    expect(unliked.status()).toBe(204);
  }
  await page.getByTestId("selection-bar").getByRole("button", { name: "Clear" }).click();
  await expect(page.getByTestId("selection-bar")).toHaveCount(0);

  const playlistResponse = await page.request.post("/api/v1/playlists", {
    headers: { "X-Mukke": "1" },
    data: { name: `Library test ${Date.now()}` },
  });
  expect(playlistResponse.ok()).toBe(true);
  const playlist = (await playlistResponse.json()) as { id: string; name: string };
  await page.reload();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
  const sidebarLink = page
    .locator('[data-testid="sidebar-playlist"]')
    .filter({ hasText: playlist.name });
  await expect(sidebarLink).toBeVisible();
  const dragged = page.waitForResponse(
    (response) =>
      response.url().endsWith(`/api/v1/playlists/${playlist.id}/items`) &&
      response.request().method() === "POST",
  );
  await rows.nth(1).dragTo(sidebarLink);
  expect((await dragged).ok()).toBe(true);
  await expect(
    page.locator('[data-slot="toast"]').filter({ hasText: playlist.name }).first(),
  ).toBeVisible();

  await rows.nth(0).click({ button: "right", position: { x: 200, y: 20 } });
  await page.getByRole("menuitem", { name: /Add to playlist/ }).hover();
  const added = page.waitForResponse(
    (response) =>
      response.url().endsWith(`/api/v1/playlists/${playlist.id}/items`) &&
      response.request().method() === "POST",
  );
  await page.getByRole("menuitem", { name: playlist.name, exact: true }).click();
  expect((await added).ok()).toBe(true);
  await page.request.delete(`/api/v1/playlists/${playlist.id}`, {
    headers: { "X-Mukke": "1" },
  });

  await page.keyboard.press("Control+k");
  const palette = page.getByLabel("Search library, playlists and commands");
  await palette.fill("Go to albums");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/albums$/);
  expect(errors).toEqual([]);
});

test("search page groups results and plays the top result", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const target = library.tracks.find((track) => track.title === "Morning") ?? library.tracks[0]!;

  await page.goto("/search");
  const input = page.getByLabel("Search library");
  await expect(input).toBeFocused();
  await input.fill("Testers");
  await expect(page.getByTestId("search-top-result")).toContainText("The Testers");
  await expect(page.getByRole("heading", { name: "Albums", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Tracks", exact: true })).toBeVisible();

  await input.fill("Morning");
  await expect(page.getByTestId("search-top-result")).toContainText(target.title);
  await expect(page.getByRole("heading", { name: "No results" })).toHaveCount(0);
  const mediaRequest = page.waitForRequest((request) =>
    request.url().includes(`/api/v1/media/tracks/${target.id}/original`),
  );
  await page.getByTestId("search-top-result").getByRole("button", { name: /Play/ }).click();
  await mediaRequest;
  await input.fill("zzzzzz");
  await expect(page.getByText("No results")).toBeVisible();
  expect(errors).toEqual([]);
});

test("artists page sorts and opens an artist", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const artist = library.artists.find((item) => item.name === "The Testers") ?? library.artists[0]!;
  await page.goto("/artists");
  await expect(page.getByRole("heading", { name: "Artists" })).toBeVisible();
  await page.getByLabel("Sort artists").click();
  await page.getByRole("option", { name: "Track count" }).click();
  const rows = page.getByTestId("artist-row");
  const row = page.locator(`[data-testid="artist-row"][data-artist-id="${artist.id}"]`);
  await expect(row).toHaveCount(1);
  await row.click();
  await expect(page).toHaveURL(new RegExp(`/artists/${artist.id}$`));
  await expect(page.getByTestId("artist-title")).toHaveText(artist.name);
  await expect(page.getByTestId("artist-play")).toBeVisible();
  expect(errors).toEqual([]);
});

test("keyboard list navigation and palette commands", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const library = await fetchLibrary(page);
  const ascOrder = [...library.tracks].sort((a, b) => a.title.localeCompare(b.title));
  await page.goto("/tracks");
  const first = page.locator(
    `[data-testid="track-row"][data-track-id="${ascOrder[0]!.id}"]`,
  );
  await first.focus();
  await expect(first).toBeFocused();
  await page.keyboard.press("j");
  const second = page.locator(
    `[data-testid="track-row"][data-track-id="${ascOrder[1]!.id}"]`,
  );
  await expect(second).toBeFocused();
  const mediaRequest = page.waitForRequest((request) =>
    request.url().includes(`/api/v1/media/tracks/${ascOrder[1]!.id}/original`),
  );
  await page.keyboard.press("Enter");
  await mediaRequest;
  await page.keyboard.press(" ");
  await expect(page.getByTestId("selection-bar")).toContainText("1 selected");

  await page.keyboard.press("Control+k");
  const palette = page.getByLabel("Search library, playlists and commands");
  await palette.fill("Play selection next");
  await expect(page.getByRole("option", { name: /^Play selection next/ })).toBeVisible();
  await palette.fill("Add selection to playlist");
  await expect(page.getByRole("option", { name: /^Add selection to playlist/ })).toBeVisible();
  await palette.fill("Go to albums");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/albums$/);
  expect(errors).toEqual([]);
});

test("guests browse without like and playlist actions", async ({ page, request }) => {
  const errors = watchErrors(page);
  const loginResponse = await request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, deviceName: "e2e library admin", client: "desktop" },
  });
  expect(loginResponse.ok()).toBe(true);
  const { token } = (await loginResponse.json()) as { token: string };
  const pinResponse = await request.post("/api/v1/admin/guest-pins", {
    headers: { Authorization: `Bearer ${token}`, "X-Mukke": "1" },
    data: { label: "e2e library guest" },
  });
  expect(pinResponse.ok()).toBe(true);
  const { pin } = (await pinResponse.json()) as { pin: string };

  await page.goto("/guest");
  for (const digit of pin) {
    await page.getByRole("button", { name: digit, exact: true }).click();
  }
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Recently played" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Liked albums" })).toHaveCount(0);

  const library = await fetchLibrary(page);
  const album = library.albums[0]!;
  await page.goto(`/albums/${album.id}`);
  await expect(page.getByTestId("album-play")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Like / })).toHaveCount(0);
  await page.getByTestId("album-actions").click();
  await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /Add to playlist/ })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: /^Like$/ })).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.goto("/tracks");
  await expect(page.getByTestId("track-row").first()).toBeVisible();
  await page.getByTestId("track-row").first().click({ button: "right", position: { x: 200, y: 20 } });
  await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /Add to playlist/ })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: /^Like$/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+k");
  const palette = page.getByLabel("Search library, playlists and commands");
  await palette.fill("Add selection to playlist");
  await expect(page.getByRole("option", { name: /^Add selection to playlist/ })).toHaveCount(0);
  await palette.fill("Like or unlike selection");
  await expect(page.getByRole("option", { name: /^Like or unlike selection/ })).toHaveCount(0);
  expect(errors).toEqual([]);
});

async function loginPhone(page: Page): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
}

async function phoneContext(browser: Browser) {
  return browser.newContext({
    baseURL: test.info().project.use.baseURL,
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
}

test("phone: tapping a track row plays it, actions and checkbox are visible", async ({
  browser,
}) => {
  const context = await phoneContext(browser);
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await loginPhone(page);
    const library = await fetchLibrary(page);
    expect(library.tracks.length).toBeGreaterThan(0);
    await page.goto("/tracks");
    const rows = page.getByTestId("track-row");
    await expect(rows.first()).toBeVisible();
    await expect(page.getByRole("button", { name: "Sort by album" })).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Sort by added" })).toHaveCount(0);
    const firstId = await rows.first().getAttribute("data-track-id");
    expect(firstId).toBeTruthy();
    const mediaRequest = page.waitForRequest((request) =>
      request.url().includes(`/api/v1/media/tracks/${firstId}/original`),
    );
    await rows.first().tap();
    await mediaRequest;
    await expect(page.getByTestId("selection-bar")).toHaveCount(0);
    const actions = page.getByTestId("track-actions").first();
    await expect(actions).toBeVisible();
    await actions.tap();
    await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menuitem", { name: "Play", exact: true })).toHaveCount(0);
    await rows.first().getByTestId("track-select").tap();
    await expect(page.getByTestId("selection-bar")).toContainText("1 selected");
    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("phone: back from an album returns to the grid and unfolding keeps the first album visible", async ({
  browser,
}) => {
  const context = await phoneContext(browser);
  const page = await context.newPage();
  const errors = watchErrors(page);
  try {
    await loginPhone(page);
    await page.goto("/albums");
    await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
    const grid = page.getByTestId("album-grid");
    const firstCard = page.getByTestId("album-card").first();
    await expect(firstCard).toBeVisible();
    const firstId = await firstCard.getAttribute("data-album-id");
    expect(firstId).toBeTruthy();
    const firstAfter = page.locator(
      `[data-testid="album-card"][data-album-id="${firstId}"]`,
    );
    await firstCard.locator("a").first().tap();
    await expect(page).toHaveURL(new RegExp(`/albums/${firstId}$`));
    await page.goBack();
    await expect(page).toHaveURL(/\/albums$/);
    await expect(firstAfter).toBeVisible();
    await page.setViewportSize({ width: 840, height: 880 });
    await expect
      .poll(async () => {
        const gridBox = await grid.boundingBox();
        const cardBox = await firstAfter.boundingBox();
        return (
          gridBox !== null &&
          cardBox !== null &&
          cardBox.y >= gridBox.y - 1 &&
          cardBox.y < gridBox.y + gridBox.height
        );
      })
      .toBe(true);
    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});
