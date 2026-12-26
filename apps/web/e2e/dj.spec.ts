import { expect, test } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface Change {
  entity: string;
  op: string;
  id: string;
}

test("the auto DJ mixes into the next song and can be turned off again", async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Username").fill(E2E_USERNAME);
  await page.getByLabel("Password").fill(E2E_PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  const { changes } = (await (await page.request.get("/api/v1/sync?since=0&limit=5000")).json()) as {
    changes: Change[];
  };
  const songs = changes
    .filter(({ entity, op }) => entity === "track" && op === "upsert")
    .map(({ id }) => id)
    .slice(0, 4);
  const trackIds = Array.from({ length: 15 }, () => songs).flat();
  const headers = { "X-Mukke": "1" };
  const created = await page.request.post("/api/v1/playlists", { headers, data: { name: "DJ set" } });
  const { id } = (await created.json()) as { id: string };
  await page.request.post(`/api/v1/playlists/${id}/items`, { headers, data: { trackIds } });
  await page.goto(`/playlists/${id}`);
  await page.getByRole("button", { name: /^Play/ }).first().click();
  await expect(page.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause");
  await page.getByTestId("player-cover").press("Enter");

  const player = page.getByTestId("now-playing");
  await player.getByRole("button", { name: "Auto DJ", exact: true }).first().click();
  await player.getByRole("button", { name: "Start the auto DJ" }).click();
  await expect(player.getByTestId("dj-timeline")).toBeVisible();
  await expect(player.getByTestId("player-dj")).toHaveAttribute("aria-pressed", "true");
  await player.getByTestId("dj-mix-now").click();
  await expect(player.getByText("Coming in")).toBeVisible();

  await player.getByTestId("player-eternal").click();
  await expect(player.getByTestId("dj-switch")).not.toBeChecked();
  await expect(player.getByRole("button", { name: "Start the auto DJ" })).toBeVisible();
  await player.getByTestId("player-eternal").click();
  await expect(player.getByTestId("player-eternal")).toHaveAttribute("aria-pressed", "false");
});
