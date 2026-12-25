import { expect, test } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

test("the song menu opens similar songs from the library and new ones", async ({ page }) => {
  const login = await page.request.post("/api/v1/auth/login", {
    data: { username: E2E_USERNAME, password: E2E_PASSWORD, client: "web", deviceName: "e2e" },
  });
  expect(login.ok()).toBe(true);
  let neighbour = "";
  let searches = 0;
  const dismissed: string[] = [];
  await page.route("**/api/v1/similarity", (route) => route.fulfill({ json: { analysed: 2, total: 2 } }));
  await page.route("**/api/v1/tracks/*/similar", (route) => route.fulfill({ json: { trackIds: [neighbour] } }));
  await page.route("**/api/v1/tracks/*/suggestions/refresh", (route) => {
    searches += 1;
    return route.fulfill({ status: 204 });
  });
  await page.route("**/api/v1/tracks/*/suggestions", (route) => {
    const seed = new URL(route.request().url()).pathname.split("/")[4];
    const song = { id: "s1", title: "Brand new", artists: ["Newcomer"], because: seed };
    return route.fulfill({
      json: searches === 0
        ? { items: [], refreshedAt: null, working: false }
        : { items: [song], refreshedAt: 1, working: false },
    });
  });
  await page.route("**/api/v1/suggestions/s1", (route) => {
    dismissed.push(route.request().method());
    return route.fulfill({ status: 204 });
  });

  await page.goto("/tracks");
  const rows = page.locator("[data-track-id]");
  await expect(rows.nth(1)).toBeVisible();
  neighbour = (await rows.nth(1).getAttribute("data-track-id")) ?? "";
  await rows.first().getByTestId("track-actions").click();
  await page.getByRole("menuitem", { name: "Find similar songs" }).click();

  await expect(page).toHaveURL(/\/similar\//);
  await expect(page.getByTestId("similar-track")).toHaveCount(1);
  await expect(page.getByTestId("similar-track")).toHaveAttribute("data-track-id", neighbour);
  const suggestion = page.getByTestId("suggestion");
  await expect(suggestion).toContainText("Brand new");
  await expect(suggestion).not.toContainText("Because you like");
  expect(searches).toBeGreaterThan(0);

  await suggestion.getByRole("button", { name: "Not interested in Brand new" }).click();
  await expect(suggestion).toHaveCount(0);
  expect(dismissed).toEqual(["DELETE"]);
});
