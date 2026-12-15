import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";
import { fileURLToPath } from "node:url";

const uploadFixture = fileURLToPath(new URL("./fakes/upload.mp3", import.meta.url));

interface IngestJob {
  id: string;
  status: string;
  title: string;
  playlistId?: string | null;
  items: { id: string; title: string; status: string; trackId?: string | null }[];
}

async function login(page: Page, waitForSync = false): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password", { exact: true }).fill(E2E_PASSWORD);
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
    errors.push(text);
  });
  return errors;
}

async function openDownloadsWithShortcut(page: Page): Promise<void> {
  const navLink = page.locator('[data-slot="sidebar"] [data-nav-id="ingest.downloads"]');
  await expect(navLink).toBeVisible();
  await page.keyboard.press("d");
  await expect(page).toHaveURL(/\/downloads$/);
  await expect(page.getByLabel("Search YouTube Music")).toBeFocused();
}

test("search, download a song with progress, play it and preview an album", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  await openDownloadsWithShortcut(page);

  const search = page.getByLabel("Search YouTube Music");
  await search.fill("midnight");
  const result = page
    .getByTestId("search-result")
    .filter({ hasText: "Midnight" });
  await expect(result).toBeVisible();
  await expect(result).toContainText("The Testers");
  await expect(result).toContainText("First Light");
  await expect(result).toContainText("2024");
  await expect(result).toContainText("0:02");

  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/jobs") &&
      response.request().method() === "POST",
  );
  await search.press("Enter");
  const createdResponse = await created;
  expect(createdResponse.ok()).toBe(true);
  const job = (await createdResponse.json()) as IngestJob;
  const jobCard = page.locator(`[data-testid="ingest-job"][data-job-id="${job.id}"]`);
  await expect(jobCard).toBeVisible();
  await expect(page.locator('[data-testid="ingest-job"][data-status="running"]')).toBeVisible({
    timeout: 5000,
  });
  await expect(
    page.locator('[data-slot="sidebar"] [data-testid="downloads-badge"]'),
  ).toBeVisible();
  await expect(jobCard.getByRole("progressbar")).toBeVisible();
  await expect(jobCard).toHaveAttribute("data-status", "done", { timeout: 20_000 });
  await expect(jobCard.getByRole("button", { name: "Play Midnight" })).toBeVisible();
  await expect(jobCard.getByRole("button", { name: "Go to album for Midnight" })).toBeEnabled({
    timeout: 5000,
  });

  const media = page.waitForRequest(
    (request) =>
      request.url().includes("/api/v1/media/tracks/") && request.method() === "GET",
  );
  await jobCard.getByRole("button", { name: "Play Midnight" }).click();
  expect((await media).url()).toContain("/original");
  await expect(page.locator('[data-testid="downloads-badge"]')).toHaveCount(0);

  await search.fill("");
  await search.fill("midnight");
  await expect(result.getByTestId("in-library-badge")).toBeVisible();
  await expect(result.getByTestId("in-library-badge")).toHaveAttribute("href", /\/albums\//);

  await page.getByRole("button", { name: "Albums" }).click();
  await search.fill("night");
  const albumResult = page
    .getByTestId("search-result")
    .filter({ hasText: "Night Drive" });
  await expect(albumResult).toBeVisible();
  await albumResult.getByRole("button", { name: "Preview Night Drive" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Night Drive" })).toBeVisible();
  await expect(dialog.getByTestId("album-preview-track")).toHaveCount(3);
  await expect(dialog).toContainText("Starlight");
  await expect(dialog).toContainText("Afterglow");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("failed job shows the error and retry completes it", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  await openDownloadsWithShortcut(page);

  const search = page.getByLabel("Search YouTube Music");
  await search.fill("fail");
  const result = page
    .getByTestId("search-result")
    .filter({ hasText: "Fail Once" });
  await expect(result).toBeVisible();
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/jobs") &&
      response.request().method() === "POST",
  );
  await result.getByRole("button", { name: "Download Fail Once" }).click();
  const job = (await (await created).json()) as IngestJob;
  const jobCard = page.locator(`[data-testid="ingest-job"][data-job-id="${job.id}"]`);
  await expect(jobCard).toHaveAttribute("data-status", "failed", { timeout: 20_000 });
  await expect(jobCard.getByRole("alert")).toContainText(/extract/i);
  const retry = jobCard.getByRole("button", { name: /Retry/ });
  await expect(retry).toBeVisible();
  const retried = page.waitForResponse(
    (response) =>
      response.url().endsWith(`/api/v1/ingest/jobs/${job.id}/retry`) &&
      response.request().method() === "POST",
  );
  await retry.click();
  expect((await retried).ok()).toBe(true);
  await expect(jobCard).toHaveAttribute("data-status", "done", { timeout: 20_000 });
  await expect(jobCard.getByRole("button", { name: "Play Fail Once" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("upload a file with per-file progress", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  await openDownloadsWithShortcut(page);
  const uploaded = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/uploads") &&
      response.request().method() === "POST",
  );
  await page.getByTestId("upload-input").setInputFiles(uploadFixture);
  await expect(page.getByTestId("upload-item")).toContainText("upload.mp3");
  const response = await uploaded;
  expect(response.ok()).toBe(true);
  const job = (await response.json()) as IngestJob;
  const jobCard = page.locator(`[data-testid="ingest-job"][data-job-id="${job.id}"]`);
  await expect(jobCard).toBeVisible();
  await expect(jobCard).toHaveAttribute("data-status", "done", { timeout: 20_000 });
  await expect(jobCard).toContainText("Upload Test");
  await expect(jobCard.getByRole("button", { name: "Play Upload Test" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("pasted URL switches to import mode, remembers playlist and imports", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  const playlistName = `Ingest target ${Date.now()}`;
  const playlistResponse = await page.request.post("/api/v1/playlists", {
    headers: { "X-Mukke": "1" },
    data: { name: playlistName },
  });
  expect(playlistResponse.ok()).toBe(true);
  const playlist = (await playlistResponse.json()) as { id: string };
  await expect
    .poll(async () => {
      const sync = await page.request.get("/api/v1/sync?since=0&limit=5000");
      const body = (await sync.json()) as { changes: { entity: string; data?: { name?: string } }[] };
      return body.changes.some(
        (change) => change.entity === "playlist" && change.data?.name === playlistName,
      );
    })
    .toBe(true);
  await openDownloadsWithShortcut(page);
  const trigger = page.getByLabel("Target playlist");
  await trigger.click();
  await page.getByRole("option", { name: playlistName, exact: true }).click();
  await expect(trigger).toContainText(playlistName);

  await page.reload();
  await expect(page.getByTestId("downloads-page")).toBeVisible();
  await expect(page.getByLabel("Target playlist")).toContainText(playlistName);

  const search = page.getByLabel("Search YouTube Music");
  await search.fill("https://example.test/url-import");
  const urlInput = page.getByLabel("Import URL");
  await expect(urlInput).toBeVisible();
  await expect(urlInput).toHaveValue("https://example.test/url-import");
  await expect(urlInput).toBeFocused();
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/jobs") &&
      response.request().method() === "POST",
  );
  await urlInput.press("Enter");
  const job = (await (await created).json()) as IngestJob;
  expect(job.playlistId).toBe(playlist.id);
  const jobCard = page.locator(`[data-testid="ingest-job"][data-job-id="${job.id}"]`);
  await expect(jobCard).toHaveAttribute("data-status", "done", { timeout: 20_000 });
  await expect(jobCard).toContainText("Url Song");
  expect(errors).toEqual([]);
});

test("duplicate job links the existing track and downloads anyway", async ({ page }) => {
  const errors = watchErrors(page);
  await login(page, true);
  await openDownloadsWithShortcut(page);
  const search = page.getByLabel("Search YouTube Music");
  await search.fill("midnight");
  const result = page
    .getByTestId("search-result")
    .filter({ hasText: "Midnight" });
  await expect(result.getByTestId("in-library-badge")).toBeVisible();
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/jobs") &&
      response.request().method() === "POST",
  );
  await result.getByRole("button", { name: "Download Midnight" }).click();
  const duplicate = (await (await created).json()) as IngestJob;
  const duplicateCard = page.locator(
    `[data-testid="ingest-job"][data-job-id="${duplicate.id}"]`,
  );
  await expect(duplicateCard).toHaveAttribute("data-status", "duplicate", {
    timeout: 20_000,
  });
  const duplicateLink = duplicateCard.getByTestId("duplicate-link");
  await expect(duplicateLink).toBeVisible();
  await expect(duplicateLink).toHaveAttribute("href", /\/albums\//);
  const forced = page.waitForResponse(
    (response) =>
      response.url().endsWith("/api/v1/ingest/jobs") &&
      response.request().method() === "POST",
  );
  await duplicateCard.getByRole("button", { name: "Download Midnight anyway" }).click();
  const forcedJob = (await (await forced).json()) as IngestJob;
  const forcedCard = page.locator(
    `[data-testid="ingest-job"][data-job-id="${forcedJob.id}"]`,
  );
  await expect(forcedCard).toHaveAttribute("data-status", "done", { timeout: 20_000 });
  await expect(forcedCard.getByRole("button", { name: "Play Midnight" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("downloads are hidden for guests", async ({ page, request }) => {
  const errors = watchErrors(page);
  const loginResponse = await request.post("/api/v1/auth/login", {
    headers: { "X-Mukke": "1" },
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, deviceName: "e2e ingest admin", client: "desktop" },
  });
  expect(loginResponse.ok()).toBe(true);
  const { token } = (await loginResponse.json()) as { token: string };
  const pinResponse = await request.post("/api/v1/admin/guest-pins", {
    headers: { Authorization: `Bearer ${token}`, "X-Mukke": "1" },
    data: { label: "e2e ingest guest" },
  });
  expect(pinResponse.ok()).toBe(true);
  const { pin } = (await pinResponse.json()) as { pin: string };
  await page.goto("/guest");
  await page.getByRole("textbox", { name: "PIN" }).fill(pin);
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await expect(
    page.locator('[data-slot="sidebar"] [data-nav-id="ingest.downloads"]'),
  ).toHaveCount(0);
  await page.keyboard.press("d");
  await expect(page).not.toHaveURL(/\/downloads$/);
  await page.goto("/downloads");
  await expect(page.getByText("Not available for guests")).toBeVisible();
  expect(errors).toEqual([]);
});
