import { RouterProvider, createRouter } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { bootSession, useSession } from "./data/session";
import { routeTree } from "./routeTree.gen";
import { initMotion, transitionTypes } from "./shell/motion";
import { RouteSkeleton } from "./shell/route-skeleton";
import { initTheme } from "./shell/theme";
import "./index.css";

const router = createRouter({
  routeTree,
  defaultPreload: "intent",
  defaultPendingComponent: RouteSkeleton,
  scrollRestoration: true,
  scrollToTopSelectors: ["main"],
  defaultViewTransition: { types: transitionTypes },
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}

// iOS Safari applies :active only when a touch listener exists.
document.addEventListener("touchstart", () => undefined, { passive: true });

async function start() {
  const container = document.getElementById("root");
  if (container === null) throw new Error("missing #root element");
  initTheme();
  initMotion();
  await Promise.all([
    router.load(),
    bootSession().catch(() => {
      useSession.setState({ status: "anonymous", user: null, device: null, dataReady: false });
    }),
  ]);
  createRoot(container).render(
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
