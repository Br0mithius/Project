// Keeps the app on the phone: the page and its program files (their names change with every
// build) are served from the cache, so later visits start at once and work offline. The
// page is fetched fresh when online. A new build is stored only once all of its program
// files are in the cache, and only then are the old build's files dropped, so an update
// cut off half way (a phone going offline) still leaves a whole, working app. The user's
// own data (pool, decks, settings: localStorage) and the card images (cache "clo-images")
// are never touched here.
const CACHE = "clo-app";

// The program files a page names (trunk writes them as href/src attributes).
function filesOf(html) {
  return [...new Set([...html.matchAll(/(?:href|src)="([^"]+\.(?:js|wasm|svg|webmanifest))"/g)]
    .map((m) => new URL(m[1], self.registration.scope).href))];
}

// Stores `page` (a Response for the app's page) with every file it names; returns false,
// storing nothing new, if a file can't be downloaded.
async function storeBuild(page) {
  const cache = await caches.open(CACHE);
  const html = await page.clone().text();
  const files = filesOf(html);
  for (const f of files) {
    // Program files are named by content, so a cached one is current; the manifest and
    // icon keep their names, so they are downloaded again.
    const p = new URL(f).pathname;
    if ((p.endsWith(".js") || p.endsWith(".wasm")) && await cache.match(f)) continue;
    try {
      const res = await fetch(f, { cache: "no-cache" });
      if (!res.ok) return false;
      await cache.put(f, res);
    } catch (_) {
      return false;
    }
  }
  await cache.put(self.registration.scope, page);
  // Drop program files the stored page no longer names (an older build).
  const keepNames = new Set(files);
  for (const old of await cache.keys()) {
    const p = new URL(old.url).pathname;
    if ((p.endsWith(".js") || p.endsWith(".wasm")) && !keepNames.has(old.url)) await cache.delete(old);
  }
  return true;
}

// On install, download the page and its files, so even the first visit leaves the app
// ready offline.
self.addEventListener("install", (e) => e.waitUntil((async () => {
  try {
    const page = await fetch(self.registration.scope, { cache: "no-cache" });
    if (page.ok) await storeBuild(page);
  } catch (_) { /* offline: the fetch handler stores the build later */ }
  await self.skipWaiting();
})()));
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

function isPage(url, req) {
  return req.mode === "navigate" || url.pathname.endsWith("/") || url.pathname.endsWith(".html");
}

self.addEventListener("fetch", (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (req.method !== "GET" || url.origin !== self.location.origin || url.pathname.endsWith("sw.js")) return;
  if (isPage(url, req)) {
    e.respondWith((async () => {
      try {
        const res = await fetch(req, { cache: "no-cache" });
        if (res.ok) e.waitUntil(storeBuild(res.clone()));
        return res;
      } catch (_) {
        const cache = await caches.open(CACHE);
        return (await cache.match(self.registration.scope)) || Response.error();
      }
    })());
  } else if (url.pathname.endsWith(".webmanifest") || url.pathname.endsWith(".svg")) {
    // Small files whose names don't change between builds: fresh when online, cached copy offline.
    e.respondWith((async () => {
      const cache = await caches.open(CACHE);
      try {
        const res = await fetch(req, { cache: "no-cache" });
        if (res.ok) await cache.put(req, res.clone());
        return res;
      } catch (_) {
        return (await cache.match(req)) || Response.error();
      }
    })());
  } else {
    e.respondWith((async () => {
      const cache = await caches.open(CACHE);
      const hit = await cache.match(req);
      if (hit) return hit;
      const res = await fetch(req);
      // Kept at once, so storeBuild doesn't download it again; a file no stored page
      // names is dropped when the next build is stored.
      if (res.ok) await cache.put(req, res.clone());
      return res;
    })());
  }
});
