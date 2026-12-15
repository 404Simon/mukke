const VERSION = "v1";
const SHELL_CACHE = `mukke-shell-${VERSION}`;
const ASSET_CACHE = `mukke-assets-${VERSION}`;
const ARTWORK_CACHE = `mukke-artwork-${VERSION}`;
const CURRENT_CACHES = [SHELL_CACHE, ASSET_CACHE, ARTWORK_CACHE];
const ARTWORK_LIMIT = 400;

self.addEventListener("install", (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open(SHELL_CACHE);
      await cache.add("/");
    })(),
  );
  void self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(
        names.filter((name) => !CURRENT_CACHES.includes(name)).map((name) => caches.delete(name)),
      );
      await self.clients.claim();
    })(),
  );
});

async function fetchWithTimeout(request, timeoutMs) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    return await fetch(request, { signal: controller.signal });
  } finally {
    clearTimeout(timer);
  }
}

async function trimArtworkCache(cache) {
  const keys = await cache.keys();
  for (let index = 0; index < keys.length - ARTWORK_LIMIT; index += 1) {
    await cache.delete(keys[index]);
  }
}

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;
  const url = new URL(request.url);
  if (request.mode === "navigate") {
    event.respondWith(
      (async () => {
        try {
          const response = await fetchWithTimeout(request, 3000);
          if (response.ok) {
            const cache = await caches.open(SHELL_CACHE);
            await cache.put(request, response.clone());
          }
          return response;
        } catch {
          const cache = await caches.open(SHELL_CACHE);
          const cached = await cache.match("/");
          if (cached !== undefined) return cached;
          throw new Error("navigation failed and no shell is cached");
        }
      })(),
    );
    return;
  }
  if (url.pathname.startsWith("/assets/")) {
    event.respondWith(
      (async () => {
        const cache = await caches.open(ASSET_CACHE);
        const cached = await cache.match(request);
        if (cached !== undefined) return cached;
        const response = await fetch(request);
        if (response.ok) await cache.put(request, response.clone());
        return response;
      })(),
    );
    return;
  }
  if (url.pathname.startsWith("/api/v1/media/artwork/")) {
    event.respondWith(
      (async () => {
        const cache = await caches.open(ARTWORK_CACHE);
        const cached = await cache.match(request);
        if (cached !== undefined) return cached;
        const response = await fetch(request);
        if (response.ok) {
          await cache.put(request, response.clone());
          await trimArtworkCache(cache);
        }
        return response;
      })(),
    );
  }
});
