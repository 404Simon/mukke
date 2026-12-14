import react from "@vitejs/plugin-react";
import { playwright } from "@vitest/browser-playwright";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  test: {
    projects: [
      {
        extends: true,
        test: {
          name: "unit",
          environment: "jsdom",
          include: ["src/**/*.test.{ts,tsx}"],
          exclude: ["src/audio/**/*.browser.test.ts"],
        },
      },
      {
        extends: true,
        test: {
          name: "audio-browser",
          include: ["src/audio/**/*.browser.test.ts"],
          browser: {
            enabled: true,
            headless: true,
            screenshotFailures: false,
            provider: playwright({
              launchOptions: { args: ["--autoplay-policy=no-user-gesture-required"] },
            }),
            instances: [{ browser: "chromium" }],
          },
        },
      },
    ],
  },
});
