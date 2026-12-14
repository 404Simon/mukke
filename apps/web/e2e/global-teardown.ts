import { execFileSync } from "node:child_process";

export default async function globalTeardown(): Promise<void> {
  const api = process.env.MUKKE_API_PORT ?? "4747";
  try {
    execFileSync("docker", ["rm", "-f", `mukke-e2e-${api}`], { stdio: "ignore" });
  } catch {
    // Container already gone.
  }
}
