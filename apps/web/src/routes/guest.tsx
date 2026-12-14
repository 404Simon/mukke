import { createFileRoute, lazyRouteComponent } from "@tanstack/react-router";

export const Route = createFileRoute("/guest")({
  validateSearch: (search: Record<string, unknown>): { next?: string; pin?: string } => {
    const result: { next?: string; pin?: string } = {};
    if (typeof search.next === "string") result.next = search.next;
    if (typeof search.pin === "string") result.pin = search.pin;
    return result;
  },
  component: lazyRouteComponent(() => import("../shell/auth-pages"), "GuestPage"),
});
