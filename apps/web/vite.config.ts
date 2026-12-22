import { tanstackRouter } from "@tanstack/router-plugin/vite";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { gzipSync } from "node:zlib";

const INITIAL_JS_BUDGET = 250 * 1024;

function budget(): Plugin {
  return {
    name: "mukke-budget",
    apply: "build",
    generateBundle(_options, bundle) {
      const pending = Object.values(bundle).flatMap((file) =>
        file.type === "chunk" && file.isEntry ? [file.fileName] : [],
      );
      const seen = new Set<string>();
      let bytes = 0;
      while (pending.length > 0) {
        const name = pending.pop();
        if (name === undefined || seen.has(name)) continue;
        seen.add(name);
        const file = bundle[name];
        if (file === undefined || file.type !== "chunk") continue;
        bytes += gzipSync(file.code).length;
        pending.push(...file.imports);
      }
      if (bytes > INITIAL_JS_BUDGET) {
        this.error(`initial JS is ${bytes} bytes gzipped, budget is ${INITIAL_JS_BUDGET}`);
      }
    },
  };
}

export default defineConfig({
  plugins: [tanstackRouter({ target: "react", autoCodeSplitting: true }), react(), tailwindcss(), budget()],
  server: {
    port: Number(process.env.MUKKE_WEB_PORT ?? 5173),
    strictPort: true,
    proxy: {
      "/api": { target: `http://localhost:${process.env.MUKKE_API_PORT ?? 4747}`, ws: true },
    },
  },
});
