const VERSION = "v2";
const SHELL_CACHE = `mukke-shell-${VERSION}`;
const ASSET_CACHE = `mukke-assets-${VERSION}`;
const ARTWORK_CACHE = `mukke-artwork-${VERSION}`;
const CURRENT_CACHES = [SHELL_CACHE, ASSET_CACHE, ARTWORK_CACHE];
const SHELL = "/";
const ARTWORK_LIMIT = 400;
const TRIM_EVERY = 50;
let artworkPuts = 0;

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(SHELL_CACHE).then((cache) => cache.add(SHELL)));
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

async function revalidateShell() {
  const response = await fetch(SHELL, { cache: "no-cache" });
  if (response.ok) await (await caches.open(SHELL_CACHE)).put(SHELL, response);
  return response;
}

async function shell(event) {
  const cached = await (await caches.open(SHELL_CACHE)).match(SHELL);
  const fresh = revalidateShell();
  if (cached === undefined) return fresh;
  event.waitUntil(fresh.catch(() => undefined));
  return cached;
}

async function trimArtwork(cache) {
  const keys = await cache.keys();
  await Promise.all(keys.slice(0, keys.length - ARTWORK_LIMIT).map((key) => cache.delete(key)));
}

async function cacheFirst(event, name, afterPut) {
  const cache = await caches.open(name);
  const cached = await cache.match(event.request);
  if (cached !== undefined) return cached;
  const response = await fetch(event.request);
  if (response.ok) {
    event.waitUntil(cache.put(event.request, response.clone()).then(() => afterPut?.(cache)));
  }
  return response;
}

function onArtworkPut(cache) {
  artworkPuts += 1;
  return artworkPuts % TRIM_EVERY === 0 ? trimArtwork(cache) : undefined;
}

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;
  if (request.mode === "navigate") {
    event.respondWith(shell(event));
    return;
  }
  const { pathname } = new URL(request.url);
  if (pathname.startsWith("/assets/")) {
    event.respondWith(cacheFirst(event, ASSET_CACHE));
  } else if (pathname.startsWith("/api/v1/media/artwork/")) {
    event.respondWith(cacheFirst(event, ARTWORK_CACHE, onArtworkPut));
  }
});
