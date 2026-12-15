import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => {
    errors.push(String(error));
  });
  page.on("console", (message) => {
    if (message.type() !== "error") return;
    const text = message.text();
    const url = message.location().url;
    // Expected browser network entries: the unauthenticated /auth/me probe and the /ws stub (S7 pending).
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

async function signIn(page: Page) {
  await page.goto("/");
  await expect(page).toHaveURL(/\/login\?next=%2F$/);
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/$/);
}

async function expectShell(page: Page) {
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator('[data-slot="topbar"]')).toBeVisible();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
}

test("login redirect, sign in, command palette and logout", async ({ page }) => {
  const errors = watchErrors(page);
  await page.goto("/");
  await expect(page).toHaveURL(/\/login\?next=%2F$/);
  await expect(page.getByLabel("Username")).toBeVisible();
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expectShell(page);

  await page.keyboard.press("Control+k");
  const search = page.getByLabel("Search library, playlists and commands");
  await expect(search).toBeVisible();
  await search.fill("dark theme");
  await expect(page.getByRole("option", { name: /Use dark theme/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.locator("html")).toHaveClass(/dark/);

  await page.getByTestId("account-menu-trigger").click();
  await page.getByRole("menuitem", { name: "Log out" }).click();
  await expect(page).toHaveURL(/\/login\?next=%2F$/);
  await expect(page.getByLabel("Username")).toBeVisible();
  expect(errors).toEqual([]);
});

test("guest keypad login", async ({ page, request }) => {
  const errors = watchErrors(page);
  const loginResponse = await request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, deviceName: "e2e admin", client: "desktop" },
  });
  expect(loginResponse.ok()).toBe(true);
  const { token } = (await loginResponse.json()) as { token: string };
  const pinResponse = await request.post("/api/v1/admin/guest-pins", {
    headers: { Authorization: `Bearer ${token}`, "X-Mukke": "1" },
    data: { label: "e2e guest" },
  });
  expect(pinResponse.ok()).toBe(true);
  const { pin } = (await pinResponse.json()) as { pin: string };
  expect(pin).toMatch(/^\d{8}$/);

  await page.goto("/guest");
  for (const digit of pin) {
    await page.getByRole("button", { name: digit, exact: true }).click();
  }
  await expectShell(page);
  expect(errors).toEqual([]);
});

test("dev ui route shows primitives", async ({ page }) => {
  test.skip(process.env.MUKKE_E2E_RELEASE === "1", "dev-only route");
  const errors = watchErrors(page);
  await page.goto("/dev/ui");
  await expect(page.getByRole("heading", { name: "UI primitives" })).toBeVisible();
  for (const section of ["Button", "Dialog and Sheet", "Toast, Empty state", "Command"]) {
    await expect(page.getByRole("heading", { name: section })).toBeVisible();
  }
  await page.getByRole("button", { name: "Open dialog" }).click();
  await expect(page.getByText("Dialog description with keyboard support.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByText("Dialog description with keyboard support.")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("theme switch from the account menu and no forward button", async ({ page }) => {
  const errors = watchErrors(page);
  await signIn(page);
  await expectShell(page);
  await expect(page.getByRole("button", { name: "Forward" })).toHaveCount(0);

  await page.getByTestId("account-menu-trigger").click();
  await expect(page.getByRole("menuitem", { name: /Keyboard shortcuts/ })).toBeVisible();
  await page.getByRole("menuitemradio", { name: "Dark" }).click();
  await expect(page.locator("html")).toHaveClass(/dark/);

  await page.getByTestId("account-menu-trigger").click();
  await expect(page.getByRole("menuitemradio", { name: "Light" })).toBeVisible();
  await page.keyboard.press("Escape");
  expect(errors).toEqual([]);
});

test("PWA manifest and service worker are served", async ({ request }) => {
  const manifestResponse = await request.get("/manifest.webmanifest");
  expect(manifestResponse.ok()).toBe(true);
  const manifest = (await manifestResponse.json()) as {
    display: string;
    icons: { src: string }[];
  };
  expect(manifest.display).toBe("standalone");
  expect(manifest.icons.map((icon) => icon.src)).toEqual(
    expect.arrayContaining(["/icon.svg", "/icon-maskable.svg", "/icon-192.png", "/icon-512.png"]),
  );
  const workerResponse = await request.get("/sw.js");
  expect(workerResponse.ok()).toBe(true);
  expect(await workerResponse.text()).toContain("/api/v1/media/artwork/");
});

test.describe("phone shell", () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, isMobile: true });

  test("tab bar, drawer and immersive now-playing", async ({ page }) => {
    const errors = watchErrors(page);
    await signIn(page);

    const tabBar = page.locator('[data-slot="bottom-tab-bar"]');
    await expect(tabBar).toBeVisible();
    await expect(tabBar.locator("a")).toHaveCount(4);
    await expect(page.getByRole("button", { name: "More" })).toBeVisible();
    await expect(page.locator('[data-slot="sidebar"]')).toHaveCount(0);
    await expect(page.locator('[data-slot="nav-rail"]')).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Toggle right panel" })).toHaveCount(0);
    await expect(page.locator('[data-slot="player-bar"]')).toBeVisible();

    await page.getByRole("button", { name: "More" }).click();
    const drawer = page.locator('[data-slot="sheet-content"]');
    await expect(drawer).toBeVisible();
    for (const label of ["Home", "Downloads", "Albums", "Artists", "Tracks", "Search"]) {
      await expect(drawer.getByRole("link", { name: label })).toBeVisible();
    }
    await expect(drawer.getByRole("heading", { name: "Your playlists" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(drawer).toHaveCount(0);

    await page.goto("/now-playing");
    await expect(page.locator('[data-slot="topbar"]')).toHaveCount(0);
    await expect(page.locator('[data-slot="bottom-tab-bar"]')).toHaveCount(0);
    await expect(page.locator('[data-slot="player-bar"]')).toHaveCount(0);
    expect(errors).toEqual([]);
  });
});

test.describe("fold inner shell", () => {
  test.use({ viewport: { width: 840, height: 880 }, hasTouch: true });

  test("rail, drawer and docked right panel", async ({ page }) => {
    const errors = watchErrors(page);
    await signIn(page);

    const rail = page.locator('[data-slot="nav-rail"]');
    await expect(rail).toBeVisible();
    await expect(rail.locator("a")).toHaveCount(6);
    await expect(page.locator('[data-slot="sidebar"]')).toHaveCount(0);
    await expect(page.locator('[data-slot="bottom-tab-bar"]')).toHaveCount(0);

    await page.getByRole("button", { name: "Open menu" }).click();
    const drawer = page.locator('[data-slot="sheet-content"]');
    await expect(drawer).toBeVisible();
    await expect(drawer.getByRole("link", { name: "Tracks" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(drawer).toHaveCount(0);

    await page.getByRole("button", { name: "Toggle right panel" }).click();
    const panel = page.locator('[data-slot="right-panel"]');
    await expect(panel).toBeVisible();
    await expect(panel.getByRole("button", { name: "Queue", exact: true })).toBeVisible();
    expect(errors).toEqual([]);
  });
});
