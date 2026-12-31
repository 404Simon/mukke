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

async function login(page: Page, username: string, password: string): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  const sync = page.waitForResponse(
    (response) => response.url().includes("/api/v1/sync") && response.ok(),
  );
  await page.getByRole("button", { name: "Sign in" }).click();
  await sync;
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
}

async function openAccountItem(page: Page, testId: string): Promise<void> {
  await page.getByTestId("account-menu-trigger").click();
  await page.getByTestId(testId).click();
}

test("create user, log in as them, create guest PIN, log in and revoke it", async ({ browser }) => {
  const adminContext = await browser.newContext();
  const userContext = await browser.newContext();
  const guestContext = await browser.newContext();
  const adminPage = await adminContext.newPage();
  const userPage = await userContext.newPage();
  const guestPage = await guestContext.newPage();
  const adminErrors = watchErrors(adminPage);
  const userErrors = watchErrors(userPage);
  const guestErrors = watchErrors(guestPage);

  const suffix = Date.now().toString(36);
  const username = `e2e-${suffix}`;
  const password = "initial-password-123";
  const resetPassword = "reset-password-456";
  const finalPassword = "final-password-789";
  const pinLabel = `e2e guest ${suffix}`;

  await login(adminPage, E2E_USERNAME, E2E_PASSWORD);
  await openAccountItem(adminPage, "nav-admin");
  await expect(adminPage).toHaveURL(/\/admin\/users$/);
  const adminRow = adminPage.locator(
    `[data-testid="user-row"][data-username="${E2E_USERNAME}"]`,
  );
  await expect(adminRow).toBeVisible();
  await expect(adminRow.getByRole("button", { name: "Delete dev" })).toBeDisabled();

  await adminPage.getByRole("button", { name: "New user" }).click();
  let dialog = adminPage.locator('[data-slot="dialog-content"]');
  await dialog.getByLabel("Username").fill(username);
  await dialog.getByLabel("Password").fill(password);
  await dialog.getByRole("button", { name: "Create user" }).click();
  await expect(dialog).toHaveCount(0);
  const userRow = adminPage.locator(`[data-testid="user-row"][data-username="${username}"]`);
  await expect(userRow).toBeVisible();

  await userRow.getByRole("button", { name: `Reset password for ${username}` }).click();
  dialog = adminPage.locator('[data-slot="dialog-content"]');
  await dialog.getByLabel("New password").fill(resetPassword);
  await dialog.getByRole("button", { name: "Reset password" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(userRow).toContainText("user");

  await login(userPage, username, resetPassword);
  await userPage.getByTestId("account-menu-trigger").click();
  await expect(userPage.getByTestId("nav-settings")).toBeVisible();
  await expect(userPage.getByTestId("nav-admin")).toHaveCount(0);
  await userPage.getByTestId("nav-settings").click();
  await expect(userPage).toHaveURL(/\/settings$/);
  await userPage.getByLabel("Current password").fill(resetPassword);
  await userPage.getByLabel("New password").fill(finalPassword);
  await userPage.getByRole("button", { name: "Change password" }).click();
  await expect(userPage.getByText("Password changed")).toBeVisible();
  const verifyLogin = await userPage.request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username, password: finalPassword, deviceName: "verify", client: "desktop" },
  });
  expect(verifyLogin.ok()).toBe(true);
  await userPage.goto("/admin/users");
  await expect(userPage.getByText("Admins only")).toBeVisible();

  await adminPage.getByTestId("admin-tab-guest-pins").click();
  await expect(adminPage).toHaveURL(/\/admin\/guest-pins$/);
  await adminPage.getByRole("button", { name: "New PIN" }).first().click();
  dialog = adminPage.locator('[data-slot="dialog-content"]');
  await dialog.getByLabel("Label").fill(pinLabel);
  await dialog.getByRole("button", { name: "Create PIN" }).click();
  const createdDialog = adminPage.getByTestId("created-pin-dialog");
  await expect(createdDialog).toBeVisible();
  const pin = ((await adminPage.getByTestId("new-pin-value").textContent()) ?? "").trim();
  expect(pin).toMatch(/^\d{12}$/);
  await expect(adminPage.getByTestId("pin-qr")).toBeVisible();
  await expect(createdDialog.getByRole("button", { name: "Copy PIN" })).toBeVisible();
  await createdDialog.getByRole("button", { name: "Done" }).click();
  await expect(createdDialog).toHaveCount(0);
  const pinRow = adminPage.locator(`[data-testid="guest-pin-row"][data-pin-label="${pinLabel}"]`);
  await expect(pinRow).toBeVisible();

  await guestPage.goto("/guest");
  await guestPage.getByRole("textbox", { name: "PIN" }).fill(pin);
  await expect(guestPage).toHaveURL(/\/$/);
  await expect(guestPage.locator('[data-slot="sidebar"]')).toBeVisible();
  await openAccountItem(guestPage, "nav-settings");
  await expect(guestPage.getByRole("heading", { name: "Appearance" })).toBeVisible();
  await expect(guestPage.getByRole("heading", { name: "This browser" })).toBeVisible();
  await expect(guestPage.getByRole("heading", { name: "Playback" })).toHaveCount(0);
  await expect(guestPage.getByRole("heading", { name: "Account" })).toHaveCount(0);
  await expect(guestPage.getByRole("heading", { name: "Devices" })).toHaveCount(0);

  await adminPage.getByRole("button", { name: "Refresh guest PINs" }).click();
  await expect(pinRow.getByTestId("pin-active-devices")).toContainText("1 active device");
  await pinRow.getByRole("button", { name: `Revoke ${pinLabel}` }).click();
  dialog = adminPage.locator('[data-slot="dialog-content"]');
  await dialog.getByRole("button", { name: "Revoke PIN" }).click();
  await expect(pinRow).toContainText("Revoked");
  await expect(guestPage).toHaveURL(/\/login/);
  await expect(guestPage.getByLabel("Username")).toBeVisible();

  expect(adminErrors).toEqual([]);
  expect(userErrors).toEqual([]);
  expect(guestErrors).toEqual([]);
  await Promise.all([adminContext.close(), userContext.close(), guestContext.close()]);
});

test("settings persist in the browser and library page starts rescans", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, E2E_USERNAME, E2E_PASSWORD);
  const secondDevice = await page.request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, deviceName: "e2e second device", client: "desktop" },
  });
  expect(secondDevice.ok()).toBe(true);

  await openAccountItem(page, "nav-settings");
  await expect(page).toHaveURL(/\/settings$/);
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  await page.getByLabel("ReplayGain mode").click();
  await page.getByRole("option", { name: "Album" }).click();
  expect(await page.evaluate(() => localStorage.getItem("mukke-replaygain"))).toBe("album");

  const crossfade = page.getByLabel("Crossfade length");
  await crossfade.focus();
  await page.keyboard.press("ArrowRight");
  const storedCrossfade = Number(
    await page.evaluate(() => localStorage.getItem("mukke-crossfade")),
  );
  expect(storedCrossfade).toBeGreaterThan(0);

  await page.getByLabel("Eternal threshold").fill("0.2");
  expect(await page.evaluate(() => localStorage.getItem("mukke-eternal-threshold"))).toBe("0.2");
  await page.getByLabel("Device name").fill("Living room");
  expect(await page.evaluate(() => localStorage.getItem("mukke-device-name"))).toBe("Living room");

  await page.reload();
  await expect(page.getByLabel("ReplayGain mode")).toContainText("Album");
  await expect(page.getByLabel("Eternal threshold")).toHaveValue("0.2");
  await expect(page.getByLabel("Device name")).toHaveValue("Living room");
  await expect(page.getByTestId("device-row").filter({ hasText: "This device" })).toBeVisible();
  const otherDevice = page.getByTestId("device-row").filter({ hasText: "e2e second device" });
  await expect(otherDevice).toBeVisible();
  const deleteDevice = page.waitForResponse(
    (response) =>
      response.url().includes("/api/v1/auth/devices/") &&
      response.request().method() === "DELETE",
  );
  await otherDevice.getByRole("button", { name: "Log out e2e second device" }).click();
  expect((await deleteDevice).ok()).toBe(true);
  await expect(otherDevice).toHaveCount(0);

  await openAccountItem(page, "nav-admin");
  await page.getByTestId("admin-tab-library").click();
  await expect(page).toHaveURL(/\/admin\/library$/);
  await expect(page.getByRole("heading", { name: /Library scan/ })).toBeVisible();
  const scan = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/admin/scan") && response.request().method() === "POST",
  );
  await page.getByRole("button", { name: "Full rescan" }).click();
  expect((await scan).status()).toBe(202);
  await expect(page.getByText("Full rescan started")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Scan errors" })).toBeVisible();

  expect(errors).toEqual([]);
});

test("admin changes roles and deletes users", async ({ page }) => {
  const errors = watchErrors(page);
  const username = `role-${Date.now().toString(36)}`;
  await login(page, E2E_USERNAME, E2E_PASSWORD);
  await openAccountItem(page, "nav-admin");
  await page.getByRole("button", { name: "New user" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await dialog.getByLabel("Username").fill(username);
  await dialog.getByLabel("Password").fill("role-password-123");
  await dialog.getByRole("button", { name: "Create user" }).click();
  await expect(dialog).toHaveCount(0);
  const row = page.locator(`[data-testid="user-row"][data-username="${username}"]`);
  await expect(row).toBeVisible();
  await expect(row.getByRole("table", { name: `Songs of ${username}` }).getByRole("rowheader")).toHaveCount(5);

  await page.getByLabel(`Role for ${username}`).click();
  await page.getByRole("option", { name: "Admin" }).click();
  await expect(row).toContainText("admin");
  await page.getByLabel(`Role for ${username}`).click();
  await page.getByRole("option", { name: "User" }).click();
  await expect(row).toContainText("user");

  await page.mouse.move(0, 0);
  await expect(page.locator('[data-slot="toast"]')).toHaveCount(0, { timeout: 15_000 });
  await row.getByRole("button", { name: `Delete ${username}` }).click();
  const confirm = page.locator('[data-slot="dialog-content"]');
  await confirm.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(row).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("phone viewport: login scrolls, keypad is tall, user row stacks, reset dialog fits", async ({
  browser,
}) => {
  const context = await browser.newContext({
    viewport: { width: 412, height: 915 },
    hasTouch: true,
    isMobile: true,
  });
  test.setTimeout(120_000);
  const page = await context.newPage();
  const errors = watchErrors(page);
  const username = E2E_USERNAME;

  await page.setViewportSize({ width: 412, height: 500 });
  await page.goto("/login");
  await expect(page.getByLabel("Username")).toBeVisible();
  await page.evaluate(() => {
    const main = document.querySelector("main");
    if (main !== null) main.scrollTop = main.scrollHeight;
  });
  const guestButton = page.getByRole("button", { name: "Continue as guest" });
  await expect(guestButton).toBeVisible();
  const guestBox = await guestButton.boundingBox();
  expect(guestBox).not.toBeNull();
  expect(guestBox!.y + guestBox!.height).toBeLessThanOrEqual(500);

  await page.setViewportSize({ width: 412, height: 915 });
  await guestButton.click();
  await expect(page).toHaveURL(/\/guest$/);
  const keys = page.locator('[aria-label="Numeric keypad"] button');
  await expect(keys).toHaveCount(12);
  for (const key of await keys.all()) {
    const box = await key.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.height).toBeGreaterThanOrEqual(56);
  }

  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password", { exact: true }).fill(E2E_PASSWORD);
  const sync = page.waitForResponse(
    (response) => response.url().includes("/api/v1/sync") && response.ok(),
  );
  await page.getByRole("button", { name: "Sign in" }).click();
  await sync;
  await expect(page).toHaveURL(/\/$/);

  await page.goto("/admin/users");
  const row = page.locator(`[data-testid="user-row"][data-username="${username}"]`);
  await expect(row).toBeVisible();
  const nameParagraph = row.locator("p").first();
  await expect(nameParagraph).toContainText(username);
  expect(await nameParagraph.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(
    true,
  );
  const nameBox = await nameParagraph.boundingBox();
  const roleBox = await page.getByLabel(`Role for ${username}`).boundingBox();
  expect(nameBox).not.toBeNull();
  expect(roleBox).not.toBeNull();
  expect(roleBox!.y).toBeGreaterThanOrEqual(nameBox!.y + nameBox!.height - 1);

  await row.getByRole("button", { name: `Reset password for ${username}` }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Show characters" })).toBeVisible();
  const submit = dialog.getByRole("button", { name: "Reset password" });
  await expect(submit).toBeVisible();
  const submitBox = await submit.boundingBox();
  expect(submitBox).not.toBeNull();
  expect(submitBox!.y).toBeGreaterThanOrEqual(0);
  expect(submitBox!.y + submitBox!.height).toBeLessThanOrEqual(915);
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);

  expect(errors).toEqual([]);
  await context.close();
});
