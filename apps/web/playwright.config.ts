import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

const api = process.env.MUKKE_API_PORT ?? "4747";
const web = process.env.MUKKE_WEB_PORT ?? "5173";
const release = process.env.MUKKE_E2E_RELEASE === "1";
const fakePort = Number(api) + (release ? 101 : 100);
const data = fileURLToPath(new URL(`../../dev-data/e2e-${api}`, import.meta.url));
const fakes = `http://127.0.0.1:${fakePort}`;
const binDir = fileURLToPath(new URL("./e2e/fakes/bin", import.meta.url));
const fakeServer = fileURLToPath(new URL("./e2e/fakes/server.js", import.meta.url));
const container = fileURLToPath(new URL("../../scripts/bench/e2e-container.sh", import.meta.url));
const performance = "perf.spec.ts";
const env = {
  MUKKE_BIND: `127.0.0.1:${api}`,
  MUKKE_DATA_DIR: `${data}/data`,
  MUKKE_MUSIC_DIR: `${data}/music`,
  MUKKE_COOKIE_SECURE: "false",
  MUKKE_LOGIN_LIMIT: "1000",
  MUKKE_MIN_FREE_DISK_GB: "0",
  MUKKE_FAKE_BIN_DIR: binDir,
  MUKKE_FAKE_STATE_DIR: `${data}/fake-state`,
  MUKKE_MUSICBRAINZ_URL: fakes,
  MUKKE_COVER_ART_URL: fakes,
  MUKKE_LRCLIB_URL: fakes,
};
const fakeWebServer = {
  command: `node ${fakeServer}`,
  url: `${fakes}/healthz`,
  env: { MUKKE_FAKE_PORT: String(fakePort), MUKKE_FAKE_HOST: "127.0.0.1" },
  reuseExistingServer: false,
};
const webServer = release
  ? [
      fakeWebServer,
      {
        command: `bash ${container}`,
        url: `http://127.0.0.1:4920/api/v1/healthz`,
        env: {
          MUKKE_API_PORT: api,
          MUKKE_FAKE_PORT: String(fakePort),
          MUKKE_E2E_DATA_DIR: data,
          MUKKE_E2E_PORT: "4920",
        },
        timeout: 600_000,
        reuseExistingServer: false,
      },
    ]
  : [
      fakeWebServer,
      {
        command: `rm -rf ${data} && cargo run -q -p mukke-server -- dev-seed && cargo run -q -p mukke-server -- serve --mock`,
        url: `http://127.0.0.1:${api}/api/v1/healthz`,
        env,
        timeout: 600_000,
        reuseExistingServer: false,
      },
      { command: "pnpm dev", url: `http://localhost:${web}`, env: { MUKKE_API_PORT: api, MUKKE_WEB_PORT: web }, reuseExistingServer: false },
    ];

export default defineConfig({
  testDir: "e2e",
  forbidOnly: process.env.CI !== undefined,
  globalTeardown: release ? "./e2e/global-teardown.ts" : undefined,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  workers: 1,
  use: {
    baseURL: release ? "http://127.0.0.1:4920" : `http://localhost:${web}`,
    trace: "retain-on-failure",
  },
  projects: [
    { name: "app", testIgnore: performance },
    ...(release ? [] : [{ name: "performance", testMatch: performance }]),
  ],
  webServer,
});
