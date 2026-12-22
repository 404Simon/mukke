import { createFileRoute } from "@tanstack/react-router";
import { LoginPage } from "../shell/auth-pages";

export const Route = createFileRoute("/login")({
  validateSearch: (search: Record<string, unknown>): { next?: string } =>
    typeof search.next === "string" ? { next: search.next } : {},
  component: LoginPage,
});
