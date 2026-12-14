import { expect, test, type Page } from "@playwright/test";
import { E2E_PASSWORD, E2E_USERNAME } from "./support";

interface AuditIssue {
  page: string;
  theme: string;
  kind: string;
  detail: string;
}

const PAGES = [
  "/",
  "/albums",
  "/artists",
  "/tracks",
  "/search",
  "/playlists",
  "/liked",
  "/history",
  "/downloads",
  "/settings",
  "/admin/users",
  "/admin/guest-pins",
  "/admin/library",
  "/now-playing",
];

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

async function audit(page: Page, name: string, theme: string): Promise<AuditIssue[]> {
  return page.evaluate(
    ({ pageName, themeName }) => {
      const issues: { page: string; theme: string; kind: string; detail: string }[] = [];
      const visible = (element: Element): element is HTMLElement => {
        const html = element as HTMLElement;
        const style = getComputedStyle(html);
        const rect = html.getBoundingClientRect();
        return (
          style.display !== "none" &&
          style.visibility !== "hidden" &&
          Number(style.opacity) > 0 &&
          rect.width > 0 &&
          rect.height > 0 &&
          !html.closest('[aria-hidden="true"]')
        );
      };
      const nameOf = (element: Element): string => {
        const aria = element.getAttribute("aria-label")?.trim();
        if (aria) return aria;
        const labelledBy = element.getAttribute("aria-labelledby");
        if (labelledBy) {
          const text = labelledBy
            .split(/\s+/)
            .map((id) => document.getElementById(id)?.textContent?.trim() ?? "")
            .join(" ")
            .trim();
          if (text) return text;
        }
        const title = element.getAttribute("title")?.trim();
        if (title) return title;
        if (element instanceof HTMLInputElement && element.labels !== null) {
          const label = Array.from(element.labels)
            .map((item) => item.textContent?.trim() ?? "")
            .join(" ")
            .trim();
          if (label) return label;
        }
        const text = element.textContent?.replace(/\s+/g, " ").trim();
        if (text) return text;
        const img = element.querySelector("img[alt]");
        if (img?.getAttribute("alt")?.trim()) return img.getAttribute("alt")?.trim() ?? "";
        return "";
      };
      const selectorOf = (element: Element): string => {
        const html = element as HTMLElement;
        const tag = html.tagName.toLowerCase();
        const testId = html.getAttribute("data-testid");
        const aria = html.getAttribute("aria-label");
        const text = html.textContent?.replace(/\s+/g, " ").trim().slice(0, 30) ?? "";
        return `${tag}${testId ? `[data-testid=${testId}]` : ""}${aria ? `[aria-label=${aria}]` : ""}${text ? ` "${text}"` : ""}`;
      };

      const controls = document.querySelectorAll(
        'button, a[href], input:not([type="hidden"]), select, textarea, [role="button"], [role="slider"], [role="tab"], [role="menuitem"], [role="checkbox"], [role="switch"], [role="option"]',
      );
      for (const element of controls) {
        if (!visible(element)) continue;
        if (element.getAttribute("aria-hidden") === "true") continue;
        const name = nameOf(element);
        if (!name) issues.push({ page: pageName, theme: themeName, kind: "name", detail: `${selectorOf(element)} ${element.outerHTML.slice(0, 220)}` });
      }
      for (const element of document.querySelectorAll("[tabindex]")) {
        const tabindex = Number(element.getAttribute("tabindex"));
        if (tabindex > 0 && visible(element)) {
          issues.push({
            page: pageName,
            theme: themeName,
            kind: "tabindex",
            detail: `${selectorOf(element)} tabindex=${tabindex}`,
          });
        }
      }

      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      const parse = (color: string): [number, number, number, number] => {
        const value = color.trim();
        if (context !== null) {
          context.clearRect(0, 0, 1, 1);
          context.fillStyle = "#000000";
          context.fillStyle = value;
          context.fillRect(0, 0, 1, 1);
          const data = context.getImageData(0, 0, 1, 1).data;
          return [data[0] ?? 0, data[1] ?? 0, data[2] ?? 0, (data[3] ?? 255) / 255];
        }
        return [0, 0, 0, 1];
      };
      const composite = (
        top: [number, number, number, number],
        bottom: [number, number, number, number],
      ): [number, number, number, number] => {
        const alpha = top[3] + bottom[3] * (1 - top[3]);
        if (alpha === 0) return [0, 0, 0, 0];
        return [
          (top[0] * top[3] + bottom[0] * bottom[3] * (1 - top[3])) / alpha,
          (top[1] * top[3] + bottom[1] * bottom[3] * (1 - top[3])) / alpha,
          (top[2] * top[3] + bottom[2] * bottom[3] * (1 - top[3])) / alpha,
          alpha,
        ];
      };
      const backgroundOf = (element: Element): [number, number, number, number] => {
        const chain: Element[] = [];
        for (let node: Element | null = element; node !== null; node = node.parentElement) chain.push(node);
        let result: [number, number, number, number] = [255, 255, 255, 1];
        for (const node of chain.reverse()) {
          const style = getComputedStyle(node);
          const bg = parse(style.backgroundColor);
          if (bg[3] > 0) result = composite(bg, result);
        }
        return result;
      };
      const luminance = (rgb: [number, number, number, number]): number => {
        const channel = (value: number) => {
          const normalized = value / 255;
          return normalized <= 0.04045
            ? normalized / 12.92
            : Math.pow((normalized + 0.055) / 1.055, 2.4);
        };
        return 0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2]);
      };
      const ratio = (a: [number, number, number, number], b: [number, number, number, number]): number => {
        const la = luminance(a);
        const lb = luminance(b);
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
      };
      const textNodes: { element: HTMLElement; text: string }[] = [];
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const node = walker.currentNode;
        const text = node.textContent?.replace(/\s+/g, " ").trim() ?? "";
        if (!text || node.parentElement === null) continue;
        const element = node.parentElement;
        if (!visible(element)) continue;
        if (element.closest("script, style, noscript, title")) continue;
        if (element.matches(":disabled")) continue;
        if (element.closest("[disabled]")) continue;
        textNodes.push({ element, text });
      }
      const seen = new Set<Element>();
      for (const { element, text } of textNodes) {
        if (seen.has(element)) continue;
        seen.add(element);
        const style = getComputedStyle(element);
        if (style.backgroundImage !== "none") continue;
        const color = parse(style.color);
        const background = backgroundOf(element);
        const effective = composite(color, background);
        const contrast = ratio(effective, background);
        const size = parseFloat(style.fontSize);
        const weight = Number(style.fontWeight) || 400;
        const large = size >= 24 || (size >= 18.66 && weight >= 700);
        const threshold = large ? 3 : 4.5;
        if (contrast < threshold) {
          issues.push({
            page: pageName,
            theme: themeName,
            kind: "contrast",
            detail: `${selectorOf(element)} "${text.slice(0, 40)}" ratio=${contrast.toFixed(2)} color=${style.color} bg=rgb(${background[0].toFixed(0)},${background[1].toFixed(0)},${background[2].toFixed(0)})`,
          });
        }
      }
      return issues;
    },
    { pageName: name, themeName: theme },
  );
}

test("accessible names and contrast in both themes", async ({ page }) => {
  test.setTimeout(180_000);
  const issues: AuditIssue[] = [];
  await login(page);
  const playlistResponse = await page.request.post("/api/v1/playlists", {
    headers: { "X-Mukke": "1" },
    data: { name: `A11y ${Date.now()}` },
  });
  expect(playlistResponse.ok()).toBe(true);
  const playlist = (await playlistResponse.json()) as { id: string };
  const sync = await page.request.get("/api/v1/sync?since=0&limit=5000");
  const body = (await sync.json()) as {
    changes: { entity: string; op: string; id: string }[];
  };
  const album = body.changes.find((change) => change.entity === "album" && change.op === "upsert");
  const artist = body.changes.find((change) => change.entity === "artist" && change.op === "upsert");
  const pages = [
    ...PAGES,
    `/albums/${album?.id ?? ""}`,
    `/artists/${artist?.id ?? ""}`,
    `/playlists/${playlist.id}`,
  ];
  for (const theme of ["light", "dark"]) {
    await page.evaluate((mode) => localStorage.setItem("mukke-theme", mode), theme);
    for (const path of pages) {
      await page.goto(path);
      await expect(page.locator("main")).toBeVisible();
      await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
      await page.waitForLoadState("networkidle");
      issues.push(...(await audit(page, path, theme)));
    }
  }
  await page.request.delete(`/api/v1/playlists/${playlist.id}`, {
    headers: { "X-Mukke": "1" },
  });
  expect(issues).toEqual([]);
});


test("login and guest pages have accessible names and contrast in both themes", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const issues: AuditIssue[] = [];
  const context = await browser.newContext({ baseURL: String(test.info().project.use.baseURL) });
  const page = await context.newPage();
  for (const theme of ["light", "dark"]) {
    await page.goto("/login");
    await page.evaluate((mode) => localStorage.setItem("mukke-theme", mode), theme);
    for (const path of ["/login", "/guest"]) {
      await page.goto(path);
      await expect(page.locator("main")).toBeVisible();
      await page.waitForLoadState("networkidle");
      issues.push(...(await audit(page, path, theme)));
    }
  }
  await context.close();
  expect(issues).toEqual([]);
});

test("keyboard focus order stays visible and accessible on every page", async ({ page }) => {
  test.setTimeout(180_000);
  const issues: string[] = [];
  await login(page);
  const created = await page.request.post("/api/v1/playlists", {
    headers: { "X-Mukke": "1" },
    data: { name: `A11y keys ${Date.now()}` },
  });
  expect(created.ok()).toBe(true);
  const playlist = (await created.json()) as { id: string };
  const sync = await page.request.get("/api/v1/sync?since=0&limit=5000");
  const body = (await sync.json()) as { changes: { entity: string; op: string; id: string }[] };
  const album = body.changes.find((change) => change.entity === "album" && change.op === "upsert");
  const artist = body.changes.find((change) => change.entity === "artist" && change.op === "upsert");
  const pages = [
    ...PAGES,
    `/albums/${album?.id ?? ""}`,
    `/artists/${artist?.id ?? ""}`,
    `/playlists/${playlist.id}`,
  ];
  for (const path of pages) {
    await page.goto(path);
    await expect(page.locator("main")).toBeVisible();
    await expect(page.locator("main [data-slot='spinner']")).toHaveCount(0);
    await page.waitForLoadState("networkidle");
    await page.evaluate(() => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    });
    for (let step = 0; step < 15; step += 1) {
      await page.keyboard.press("Tab");
      const focus = await page.evaluate(() => {
        const element = document.activeElement;
        if (!(element instanceof HTMLElement) || element === document.body) {
          return { empty: true, detail: "body" };
        }
        const style = getComputedStyle(element);
        const rect = element.getBoundingClientRect();
        const label =
          element.getAttribute("aria-label") ??
          element.getAttribute("title") ??
          element.textContent?.replace(/\s+/g, " ").trim().slice(0, 40) ??
          "";
        const clipped = style.clipPath.includes("inset(50%)") || rect.width < 2 || rect.height < 2;
        const hasRing = (computed: CSSStyleDeclaration): boolean =>
          (computed.outlineStyle !== "none" && computed.outlineWidth !== "0px") ||
          computed.boxShadow !== "none";
        const parent = element.parentElement;
        const parentStyle = parent === null ? null : getComputedStyle(parent);
        const parentRect = parent === null ? null : parent.getBoundingClientRect();
        const parentRing = parentStyle !== null && hasRing(parentStyle) && parentRect !== null &&
          parentRect.width > 2 && parentRect.height > 2;
        const focusVisible = hasRing(style) || parentRing;
        const hidden = clipped && !parentRing;
        return {
          empty: false,
          detail: `${element.tagName.toLowerCase()} "${label}" clipped=${clipped} outline=${style.outlineStyle} shadow=${style.boxShadow.slice(0, 30)} parentRing=${parentRing} visible=${focusVisible}`,
          hidden,
          label,
          focusVisible,
        };
      });
      if (focus.empty) continue;
      if (focus.hidden || focus.label === "" || !focus.focusVisible) {
        issues.push(`${path} step ${step + 1}: ${focus.detail}`);
      }
    }
  }
  await page.request.delete(`/api/v1/playlists/${playlist.id}`, {
    headers: { "X-Mukke": "1" },
  });
  expect(issues).toEqual([]);
});

test("keyboard-only login, search and album play work", async ({ browser }) => {
  const baseURL = String(test.info().project.use.baseURL);
  const context = await browser.newContext({ baseURL });
  const page = await context.newPage();
  await page.goto("/login");
  await expect(page.getByLabel("Username")).toBeFocused();
  await page.keyboard.type(E2E_USERNAME);
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("Password")).toBeFocused();
  await page.keyboard.type(E2E_PASSWORD);
  await page.keyboard.press("Enter");
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible();
  await page.keyboard.press("Control+k");
  const palette = page.getByLabel("Search library, playlists and commands");
  await expect(palette).toBeVisible();
  await page.keyboard.type("Go to albums");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/albums$/);
  const tabUntil = async (selector: string): Promise<void> => {
    for (let step = 0; step < 120; step += 1) {
      await page.keyboard.press("Tab");
      if (await page.locator(selector).first().evaluate((element) => element === document.activeElement)) {
        return;
      }
    }
    throw new Error(`could not reach ${selector} with Tab`);
  };
  await tabUntil('[data-testid="album-card"] a');
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/albums\/[0-9a-f-]+$/);
  await tabUntil('[data-testid="album-play"]');
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("player-toggle")).toHaveAttribute("aria-label", "Pause");
  await context.close();
});
