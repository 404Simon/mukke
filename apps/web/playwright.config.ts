import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

const api = process.env.MUKKE_API_PORT ?? "4747";
const web = process.env.MUKKE_WEB_PORT ?? "5173";
const fakePort = Number(api) + 100;
const data = fileURLToPath(new URL(`../../dev-data/e2e-${api}`, import.meta.url));
const fakes = `http://127.0.0.1:${fakePort}`;
const binDir = fileURLToPath(new URL("./e2e/fakes/bin", import.meta.url));
const fakeServer = fileURLToPath(new URL("./e2e/fakes/server.js", import.meta.url));
const env = {
  MUKKE_BIND: `127.0.0.1:${api}`,
  MUKKE_DATA_DIR: `${data}/data`,
  MUKKE_MUSIC_DIR: `${data}/music`,
  MUKKE_COOKIE_SECURE: "false",
  MUKKE_LOGIN_LIMIT: "1000",
  MUKKE_FAKE_BIN_DIR: binDir,
  MUKKE_FAKE_STATE_DIR: `${data}/fake-state`,
  MUKKE_MUSICBRAINZ_URL: fakes,
  MUKKE_COVER_ART_URL: fakes,
  MUKKE_LRCLIB_URL: fakes,
};

export default defineConfig({
  testDir: "e2e",
  use: { baseURL: `http://localhost:${web}` },
  webServer: [
    {
      command: `node ${fakeServer}`,
      url: `${fakes}/healthz`,
      env: { MUKKE_FAKE_PORT: String(fakePort) },
      reuseExistingServer: false,
    },
    {
      command: `rm -rf ${data} && cargo run -q -p mukke-server -- dev-seed && cargo run -q -p mukke-server -- serve --mock`,
      url: `http://127.0.0.1:${api}/api/v1/healthz`,
      env,
      timeout: 600_000,
      reuseExistingServer: false,
    },
    { command: "pnpm dev", url: `http://localhost:${web}`, env: { MUKKE_API_PORT: api, MUKKE_WEB_PORT: web }, reuseExistingServer: false },
  ],
});
