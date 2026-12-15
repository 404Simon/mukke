import { RouterProvider, createRouter } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { bootSession, useSession } from "./data/session";
import { routeTree } from "./routeTree.gen";
import { preloadRoute } from "./shell/preload";
import { initTheme } from "./shell/theme";
import "./index.css";

const router = createRouter({ routeTree, defaultPreload: "intent" });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}

const container = document.getElementById("root");
if (container === null) {
  throw new Error("missing #root element");
}

async function start() {
  initTheme();
  const preload = preloadRoute(router, window.location.pathname);
  try {
    await Promise.all([preload, bootSession()]);
  } catch {
    useSession.setState({ status: "anonymous", user: null, device: null, dataReady: false });
  }
  createRoot(container as HTMLElement).render(
    <StrictMode>
      <RouterProvider router={router} />
    </StrictMode>,
  );
}

if (import.meta.env.PROD && "serviceWorker" in navigator) {
  window.addEventListener("load", () => {
    void navigator.serviceWorker.register("/sw.js");
  });
}

void start();
