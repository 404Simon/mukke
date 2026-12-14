import { defineConfig } from "@playwright/test";

const api = process.env.MUKKE_API_PORT ?? "4747";
const web = process.env.MUKKE_WEB_PORT ?? "5173";
const data = `../../dev-data/e2e-${api}`;
const env = { MUKKE_BIND: `127.0.0.1:${api}`, MUKKE_DATA_DIR: `${data}/data`, MUKKE_MUSIC_DIR: `${data}/music`, MUKKE_COOKIE_SECURE: "false", MUKKE_LOGIN_LIMIT: "1000" };

export default defineConfig({
  testDir: "e2e",
  use: { baseURL: `http://localhost:${web}` },
  webServer: [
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
