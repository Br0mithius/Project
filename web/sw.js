// Keeps the app on the phone: the program files (their names change with every build)
// are served from the cache once downloaded, so later visits start at once and work
// offline. The page itself is fetched fresh when online, so a new build arrives on the
// next visit; older program files are then dropped from the cache.
const CACHE = "clo-app";

// On install, download the page and the program files it names, so even the first visit
// leaves the app ready offline.
self.addEventListener("install", (e) => e.waitUntil((async () => {
  const cache = await caches.open(CACHE);
  const page = await fetch("./", { cache: "no-cache" });
  if (!page.ok) return;
  const html = await page.clone().text();
  await cache.put("./", page);
  const files = [...html.matchAll(/(?:href|src)="([^"]+\.(?:js|wasm|svg|webmanifest))"/g)].map((m) => m[1]);
  await cache.addAll([...new Set(files)]);
  await self.skipWaiting();
})()));
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

function isPage(url, req) {
  return req.mode === "navigate" || url.pathname.endsWith("/") ||
    url.pathname.endsWith(".html") || url.pathname.endsWith(".webmanifest");
}

async function keep(req, res) {
  const cache = await caches.open(CACHE);
  await cache.put(req, res);
  // A new build's program file replaces the old one (same extension, other name).
  const url = new URL(req.url);
  const ext = url.pathname.split(".").pop();
  if (ext === "wasm" || ext === "js") {
    for (const old of await cache.keys()) {
      const o = new URL(old.url);
      if (o.pathname !== url.pathname && o.pathname.endsWith("." + ext)) await cache.delete(old);
    }
  }
}

self.addEventListener("fetch", (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (req.method !== "GET" || url.origin !== self.location.origin || url.pathname.endsWith("sw.js")) return;
  if (isPage(url, req)) {
    e.respondWith(
      fetch(req)
        .then((res) => { if (res.ok) keep(req, res.clone()); return res; })
        .catch(() => caches.match(req)),
    );
  } else {
    e.respondWith(
      caches.match(req).then((hit) => hit || fetch(req).then((res) => {
        if (res.ok) keep(req, res.clone());
        return res;
      })),
    );
  }
});
