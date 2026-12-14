import type { AnyRouter } from "@tanstack/react-router";

interface LazyLike {
  _payload?: { _status?: number; _result?: unknown };
  _init?: (payload: unknown) => unknown;
}

function isLazy(value: unknown): value is LazyLike {
  return (
    typeof value === "object" &&
    value !== null &&
    "_payload" in value &&
    typeof (value as LazyLike)._init === "function"
  );
}

function collectLazy(value: unknown, found: Set<LazyLike>): void {
  if (value === null || typeof value !== "object") return;
  if (Array.isArray(value)) {
    for (const item of value) collectLazy(item, found);
    return;
  }
  const element = value as { type?: unknown; props?: { children?: unknown } };
  if (element.type !== undefined) {
    if (isLazy(element.type)) found.add(element.type);
    collectLazy(element.props?.children, found);
  }
}

function isThenable(value: unknown): value is PromiseLike<unknown> {
  return (
    (typeof value === "object" || typeof value === "function") &&
    value !== null &&
    "then" in value &&
    typeof (value as { then?: unknown }).then === "function"
  );
}

export async function preloadRoute(router: AnyRouter, pathname: string): Promise<void> {
  if (pathname !== "/" && pathname !== "/tracks") return;
  const [routes] = router.getMatchedRoutes(pathname);
  const leaf = routes[routes.length - 1];
  const component = leaf?.options.component;
  if (typeof component !== "function") return;
  let tree: unknown;
  try {
    tree = component({});
  } catch {
    return;
  }
  const lazies = new Set<LazyLike>();
  collectLazy(tree, lazies);
  const pending: PromiseLike<unknown>[] = [];
  for (const lazy of lazies) {
    try {
      const result = lazy._init?.(lazy._payload);
      if (isThenable(result)) pending.push(result);
    } catch (thrown) {
      if (isThenable(thrown)) pending.push(thrown);
    }
  }
  await Promise.all(pending.map((item) => Promise.resolve(item).catch(() => undefined)));
}
