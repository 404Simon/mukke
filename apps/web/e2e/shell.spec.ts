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
