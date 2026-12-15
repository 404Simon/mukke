import { expect, test, type Browser, type Page } from "@playwright/test";

async function openDevUi(browser: Browser, phone: boolean): Promise<{ page: Page; close: () => Promise<void> }> {
  const context = await browser.newContext({
    baseURL: String(test.info().project.use.baseURL),
    viewport: phone ? { width: 412, height: 915 } : { width: 1280, height: 800 },
    hasTouch: phone,
    isMobile: phone,
  });
  const page = await context.newPage();
  await page.goto("/dev/ui");
  await expect(page.getByRole("button", { name: "Open dialog" })).toBeVisible();
  return { page, close: () => context.close() };
}

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "Open dialog" }).click();
  const dialog = page.locator('[data-slot="dialog-content"]');
  await expect(dialog).toBeVisible();
  return dialog;
}

async function dispatchSwipe(page: Page, selector: string, dx: number, dy: number): Promise<void> {
  await page.locator(selector).evaluate(
    (element, [moveX, moveY]) => {
      const rect = element.getBoundingClientRect();
      const startX = rect.left + rect.width / 2;
      const startY = rect.top + rect.height / 2;
      const send = (type: string, offsetX: number, offsetY: number): void => {
        element.dispatchEvent(
          new PointerEvent(type, {
            bubbles: true,
            cancelable: true,
            pointerId: 7,
            pointerType: "touch",
            isPrimary: true,
            clientX: startX + offsetX,
            clientY: startY + offsetY,
          }),
        );
      };
      send("pointerdown", 0, 0);
      send("pointermove", moveX / 2, moveY / 2);
      send("pointermove", moveX, moveY);
      send("pointerup", moveX, moveY);
    },
    [dx, dy],
  );
}

test("phone: dialog is a bottom sheet, buttons have a 44px hit area, inputs are 16px", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    const trigger = page.getByRole("button", { name: "Open dialog" });
    const box = await trigger.boundingBox();
    expect(box?.height).toBeGreaterThanOrEqual(40);
    const hit = await trigger.evaluate((element) => {
      const style = getComputedStyle(element, "::after");
      return { height: Number.parseFloat(style.height), content: style.content };
    });
    expect(hit.height).toBeGreaterThanOrEqual(44);
    expect(hit.content).not.toBe("none");
    const fontSize = await page
      .locator('[data-slot="input"]')
      .evaluate((element) => getComputedStyle(element).fontSize);
    expect(fontSize).toBe("16px");

    const dialog = await openDialog(page);
    const dialogBox = await dialog.boundingBox();
    expect(dialogBox).not.toBeNull();
    expect(Math.abs((dialogBox?.x ?? -1) - 0)).toBeLessThanOrEqual(2);
    expect(Math.abs((dialogBox?.width ?? -1) - 412)).toBeLessThanOrEqual(2);
    expect(Math.abs((dialogBox?.y ?? 0) + (dialogBox?.height ?? 0) - 915)).toBeLessThanOrEqual(2);
  } finally {
    await close();
  }
});

test("phone: Back closes the dialog and the URL is unchanged", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    await openDialog(page);
    await page.goBack();
    await expect(page.locator('[data-slot="dialog-content"]')).toHaveCount(0);
    expect(page.url()).toContain("/dev/ui");
    await expect(page.getByRole("button", { name: "Open dialog" })).toBeVisible();
  } finally {
    await close();
  }
});

test("phone: Esc closes the dialog without navigating back", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    await openDialog(page);
    await page.keyboard.press("Escape");
    await expect(page.locator('[data-slot="dialog-content"]')).toHaveCount(0);
    expect(page.url()).toContain("/dev/ui");
    await expect(page.getByRole("button", { name: "Open dialog" })).toBeVisible();
  } finally {
    await close();
  }
});

test("phone: swipe down on the dialog handle closes it", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    await openDialog(page);
    await dispatchSwipe(page, '[data-slot="dialog-handle"]', 0, 140);
    await expect(page.locator('[data-slot="dialog-content"]')).toHaveCount(0);
    expect(page.url()).toContain("/dev/ui");
  } finally {
    await close();
  }
});

test("phone: swipe towards the edge closes a right sheet", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    await page.getByRole("button", { name: "Open sheet" }).click();
    const sheet = page.locator('[data-slot="sheet-content"]');
    await expect(sheet).toBeVisible();
    await page.waitForTimeout(300);
    await dispatchSwipe(page, '[data-slot="sheet-content"]', 180, 0);
    await expect(sheet).toHaveCount(0);
    expect(page.url()).toContain("/dev/ui");
  } finally {
    await close();
  }
});

test("phone: toasts sit at the top centre", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, true);
  try {
    await page.getByRole("button", { name: "Show toast" }).evaluate((element: HTMLElement) => element.click());
    const viewport = page.locator('[data-slot="toast-viewport"]');
    await expect(page.locator('[data-slot="toast"]')).toBeVisible();
    const box = await viewport.boundingBox();
    expect(box).not.toBeNull();
    expect(Math.abs((box?.y ?? -1) - 8)).toBeLessThanOrEqual(4);
    expect(Math.abs((box?.x ?? 0) + (box?.width ?? 0) / 2 - 206)).toBeLessThanOrEqual(4);
  } finally {
    await close();
  }
});

test("desktop: dialog is centred, buttons are 32px, toasts sit above the player bar", async ({ browser }) => {
  const { page, close } = await openDevUi(browser, false);
  try {
    const box = await page.getByRole("button", { name: "Open dialog" }).boundingBox();
    expect(box?.height).toBeGreaterThanOrEqual(31);
    expect(box?.height).toBeLessThanOrEqual(33);

    const dialog = await openDialog(page);
    const dialogBox = await dialog.boundingBox();
    expect(dialogBox).not.toBeNull();
    expect(Math.abs((dialogBox?.x ?? 0) + (dialogBox?.width ?? 0) / 2 - 640)).toBeLessThanOrEqual(3);
    expect(Math.abs((dialogBox?.y ?? 0) + (dialogBox?.height ?? 0) / 2 - 400)).toBeLessThanOrEqual(3);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);

    await page.getByRole("button", { name: "Show toast" }).evaluate((element: HTMLElement) => element.click());
    await expect(page.locator('[data-slot="toast"]')).toBeVisible();
    const toastBox = await page.locator('[data-slot="toast-viewport"]').boundingBox();
    expect(toastBox).not.toBeNull();
    expect(Math.abs((toastBox?.y ?? 0) + (toastBox?.height ?? 0) - 712)).toBeLessThanOrEqual(4);
  } finally {
    await close();
  }
});
