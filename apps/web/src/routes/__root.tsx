import { Outlet, createRootRoute, useMatches, useRouter, useRouterState } from "@tanstack/react-router";
import { Suspense, lazy, useEffect, type ReactNode } from "react";
import { useSession } from "../data/session";
import { AppShell } from "../shell/layout";
import { Spinner } from "../ui/spinner";
import { ToastProvider } from "../ui/toast";
import { TooltipProvider } from "../ui/tooltip";

const DevUi = lazy(() => import("../shell/dev-ui"));

export const Route = createRootRoute({
  component: Root,
});

function Providers({ children }: { children: ReactNode }) {
  return (
    <TooltipProvider>
      <ToastProvider>{children}</ToastProvider>
    </TooltipProvider>
  );
}

function Root() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const searchStr = useRouterState({ select: (state) => state.location.searchStr });
  const status = useSession((state) => state.status);
  const matches = useMatches();
  const isDevUi = import.meta.env.DEV && pathname === "/dev/ui";
  const isAuthRoute = pathname === "/login" || pathname === "/guest";

  useEffect(() => {
    if (isDevUi) return;
    if (status === "anonymous" && !isAuthRoute) {
      const next = `${pathname}${searchStr}`;
      router.history.replace(`/login?next=${encodeURIComponent(next)}`);
    }
  }, [status, pathname, searchStr, isAuthRoute, isDevUi, router]);

  if (isDevUi) {
    return (
      <Providers>
        <Suspense fallback={null}>
          <DevUi />
        </Suspense>
      </Providers>
    );
  }

  if (status === "loading") {
    return (
      <Providers>
        <div className="grid min-h-screen place-items-center bg-background text-foreground">
          <Spinner />
        </div>
      </Providers>
    );
  }

  if (isAuthRoute) {
    return (
      <Providers>
        <Outlet />
      </Providers>
    );
  }

  if (status === "anonymous") {
    return (
      <Providers>
        <div className="grid min-h-screen place-items-center bg-background text-foreground">
          <Spinner />
        </div>
      </Providers>
    );
  }

  const inAppLayout = matches.some((match) => match.routeId === "/_app");
  if (inAppLayout) {
    return (
      <Providers>
        <Outlet />
      </Providers>
    );
  }

  return (
    <Providers>
      <AppShell>
        <Outlet />
      </AppShell>
    </Providers>
  );
}
