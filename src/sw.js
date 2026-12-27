/* Taiwan Rent Burden service worker (v1.4.0).
   App shell precache + API stale-while-revalidate + offline fallback.
   Cross-origin requests (map tiles, CDN) are never cached: offline maps
   may be blank, cached tables/calculators remain usable. */
"use strict";
const VERSION = "1.4.0";
const SHELL_CACHE = "rent-burden-shell-v" + VERSION;
const API_CACHE = "rent-burden-api-v" + VERSION;
const APP_SHELL = [
  "/",
  "/offline.html",
  "/manifest.webmanifest",
  "/icons/icon-192.png",
  "/icons/icon-512.png",
  "/icons/icon-maskable-512.png"
];

const PRECACHE_API = ["/api/counties", "/api/social-housing"];
self.addEventListener("install", (event) => {
  event.waitUntil((async () => {
    const shell = await caches.open(SHELL_CACHE);
    await shell.addAll(APP_SHELL);
    // Best-effort: seed the API cache so the first offline reload already
    // has tables (the first online page load is not SW-controlled yet).
    const api = await caches.open(API_CACHE);
    await Promise.all(PRECACHE_API.map((u) =>
      fetch(u).then((res) => { if (res && res.ok) return api.put(u, res); })
              .catch(() => null)));
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys
        .filter((k) => k !== SHELL_CACHE && k !== API_CACHE)
        .map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "SKIP_WAITING") self.skipWaiting();
});

function offlineApiResponse() {
  return new Response(JSON.stringify({
    error: "offline_no_cache",
    verdict: "cannot_judge",
    note: "Offline and no cached response yet; cannot-judge is never safe."
  }), { status: 503, headers: { "Content-Type": "application/json" } });
}

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return; // tiles/CDN: network only

  // API: stale-while-revalidate. Serve cache immediately when present,
  // refresh in the background; offline with no cache => honest 503.
  // Push config/subscribe must never be served stale from cache.
  if (url.pathname.startsWith("/api/push/")) return;
  if (url.pathname.startsWith("/api/")) {
    event.respondWith(
      caches.open(API_CACHE).then(async (cache) => {
        const cached = await cache.match(req);
        const network = fetch(req).then((res) => {
          if (res && res.ok) cache.put(req, res.clone());
          return res;
        }).catch(() => null);
        if (cached) {
          event.waitUntil(network);
          return cached;
        }
        const fresh = await network;
        return fresh || offlineApiResponse();
      })
    );
    return;
  }

  // Page navigations: network-first, then cached shell, then offline page.
  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req).then((res) => {
        const copy = res.clone();
        caches.open(SHELL_CACHE).then((cache) => cache.put("/", copy));
        return res;
      }).catch(async () => {
        const cache = await caches.open(SHELL_CACHE);
        return (await cache.match("/")) || (await cache.match("/offline.html"));
      })
    );
    return;
  }

  // Same-origin static assets (manifest, icons, sw): cache-first + refresh.
  event.respondWith(
    caches.open(SHELL_CACHE).then(async (cache) => {
      const cached = await cache.match(req);
      const network = fetch(req).then((res) => {
        if (res && res.ok) cache.put(req, res.clone());
        return res;
      }).catch(() => null);
      if (cached) {
        event.waitUntil(network);
        return cached;
      }
      const fresh = await network;
      return fresh || new Response("offline", { status: 503 });
    })
  );
});

/* Web Push framework: display only. The server stores subscriptions but
   does not send pushes yet (see /api/push/config: sending=not_implemented),
   so this handler runs only if a future sender delivers a message. */
self.addEventListener("push", (event) => {
  let data = {};
  try { data = event.data ? event.data.json() : {}; } catch (e) {
    data = { body: event.data ? event.data.text() : "" };
  }
  const title = data.title || "台灣租屋負擔 Taiwan Rent Burden";
  const options = {
    body: data.body || "",
    icon: "/icons/icon-192.png",
    badge: "/icons/icon-192.png",
    data: { url: data.url || "/" }
  };
  event.waitUntil(self.registration.showNotification(title, options));
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const target = (event.notification.data && event.notification.data.url) || "/";
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true })
      .then((clients) => {
        for (const client of clients) {
          if (new URL(client.url).origin === self.location.origin && "focus" in client) {
            client.navigate(target);
            return client.focus();
          }
        }
        return self.clients.openWindow(target);
      })
  );
});
