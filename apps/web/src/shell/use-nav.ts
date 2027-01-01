import { useRouter, useRouterState } from "@tanstack/react-router";
import { useMemo, type MouseEvent } from "react";
import { useSession } from "../data/session";
import { useSimilarityAvailable } from "../features/library/similar";
import { useRegistry, type NavItem } from "./registry";

export function useNavItems(group: NavItem["group"]): NavItem[] {
  const nav = useRegistry((state) => state.nav);
  const similarity = useSimilarityAvailable();
  const guest = useSession((state) => state.user?.role === "guest");
  return useMemo(
    () =>
      nav
        .filter(
          (item) =>
            item.group === group &&
            !(guest && item.account === true) &&
            (similarity || item.needsSimilarity !== true),
        )
        .sort((a, b) => a.order - b.order),
    [nav, group, guest, similarity],
  );
}

function isActivePath(pathname: string, to: string): boolean {
  return pathname === to || (to !== "/" && pathname.startsWith(`${to}/`));
}

export function useNavLink(to: string) {
  const router = useRouter();
  const active = useRouterState({ select: (state) => isActivePath(state.location.pathname, to) });
  const preload = () => {
    void router.preloadRoute({ to });
  };
  return {
    href: to,
    "aria-current": active ? ("page" as const) : undefined,
    onPointerDown: preload,
    onFocus: preload,
    onClick: (event: MouseEvent) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) {
        return;
      }
      event.preventDefault();
      router.history.push(to);
    },
  };
}
