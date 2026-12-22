import { createFileRoute } from "@tanstack/react-router";
import { GuestPage } from "../shell/auth-pages";

export const Route = createFileRoute("/guest")({
  validateSearch: (search: Record<string, unknown>): { next?: string; pin?: string } => {
    const result: { next?: string; pin?: string } = {};
    if (typeof search.next === "string") result.next = search.next;
    if (typeof search.pin === "string") result.pin = search.pin;
    return result;
  },
  component: GuestPage,
});
