export const E2E_USERNAME = process.env.MUKKE_E2E_USERNAME ?? "dev";
export const E2E_PASSWORD =
  process.env.MUKKE_E2E_PASSWORD ??
  (process.env.MUKKE_E2E_RELEASE === "1" ? "dev-password-123" : "dev");
