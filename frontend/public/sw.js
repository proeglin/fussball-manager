// Service Worker fuer die Fussball-Saison-PWA (nur im Browser-Modus registriert).
// Subpath-faehig: alle App-Shell-URLs werden relativ zu self.registration.scope aufgeloest.
// - Navigation/HTML: Network-First mit Cache-Fallback auf die App-Shell.
// - Gehashte Assets (./assets/): Cache-First.
// - WASM-Kern, Manifest & Icons: Stale-While-Revalidate (sofort offline startbar).
// - Externe Club-Logos (z. B. thesportsdb.com): Cache-gestuetzt mit sauberem Offline-Fallback.
const SHELL_CACHE = "saison-pwa-v3";
const LOGO_CACHE = "saison-logos-v1";

const PRECACHE_REL_PATHS = [
  "./",
  "./index.html",
  "./manifest.webmanifest",
  "./icons/icon-192.png",
  "./icons/icon-512.png",
  "./icons/icon-512-maskable.png",
  "./icons/apple-touch-icon.png",
  "./wasm/sim_wasm.js",
  "./wasm/sim_wasm_bg.wasm",
];

const EMPTY_SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1" viewBox="0 0 1 1"></svg>';

function getBaseUrl() {
  return new URL("./", (self.registration && self.registration.scope) || self.location.href);
}

function scopeUrl(relPath) {
  return new URL(relPath, getBaseUrl()).href;
}

self.addEventListener("install", (event) => {
  const precacheUrls = PRECACHE_REL_PATHS.map(scopeUrl);
  event.waitUntil(
    caches
      .open(SHELL_CACHE)
      .then((cache) => cache.addAll(precacheUrls))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key !== SHELL_CACHE && key !== LOGO_CACHE)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;

  const url = new URL(request.url);
  if (url.protocol !== "http:" && url.protocol !== "https:") return;

  // Externe Assets (insbesondere thesportsdb.com Club-Logos) isoliert cachen und offline sauber abfangen.
  if (url.origin !== self.location.origin) {
    event.respondWith(handleCrossOrigin(request));
    return;
  }

  const baseUrl = getBaseUrl();
  const basePath = baseUrl.pathname;

  // Service-Worker-Skript selbst immer direkt ueber das Netzwerk aktualisieren.
  if (url.pathname === `${basePath}sw.js`) {
    return;
  }

  const indexUrl = scopeUrl("./index.html");
  const rootUrl = scopeUrl("./");

  // Navigations-/HTML-Anfragen: Network-First mit Offline-Fallback auf gecachte App-Shell.
  if (
    request.mode === "navigate" ||
    url.pathname === basePath ||
    url.pathname === `${basePath}index.html`
  ) {
    event.respondWith(networkFirstNavigation(request, indexUrl, rootUrl));
    return;
  }

  // Gehashte Vite-Assets: Cache-First.
  if (url.pathname.startsWith(`${basePath}assets/`)) {
    event.respondWith(cacheFirst(request, SHELL_CACHE));
    return;
  }

  // WASM-Kern, Icons, Manifest und uebrige Same-Origin-Dateien: Stale-While-Revalidate.
  event.respondWith(staleWhileRevalidate(request, SHELL_CACHE));
});

async function networkFirstNavigation(request, indexUrl, rootUrl) {
  const cache = await caches.open(SHELL_CACHE);
  try {
    const response = await fetch(request);
    if (response && response.ok) {
      cache.put(request, response.clone()).catch(() => {});
      cache.put(indexUrl, response.clone()).catch(() => {});
    }
    return response;
  } catch {
    return (
      (await cache.match(request)) ||
      (await cache.match(indexUrl)) ||
      (await cache.match(rootUrl)) ||
      new Response("Offline", { status: 503, statusText: "Offline" })
    );
  }
}

async function cacheFirst(request, cacheName) {
  const cache = await caches.open(cacheName);
  const cached = await cache.match(request);
  if (cached) return cached;

  const response = await fetch(request);
  if (response && response.ok) {
    cache.put(request, response.clone()).catch(() => {});
  }
  return response;
}

async function staleWhileRevalidate(request, cacheName) {
  const cache = await caches.open(cacheName);
  const cached = await cache.match(request);

  const networkPromise = fetch(request)
    .then((response) => {
      if (response && response.ok) {
        cache.put(request, response.clone()).catch(() => {});
      }
      return response;
    })
    .catch(() => null);

  if (cached) {
    return cached;
  }
  const networkResponse = await networkPromise;
  if (networkResponse) {
    return networkResponse;
  }
  return new Response("Offline", { status: 503, statusText: "Offline" });
}

async function handleCrossOrigin(request) {
  const cache = await caches.open(LOGO_CACHE);
  const cached = await cache.match(request);
  try {
    const response = await fetch(request);
    if (response && (response.ok || response.type === "opaque")) {
      cache.put(request, response.clone()).catch(() => {});
    }
    return response;
  } catch {
    if (cached) return cached;
    if (request.destination === "image") {
      return new Response(EMPTY_SVG, {
        status: 200,
        headers: { "Content-Type": "image/svg+xml" },
      });
    }
    return new Response("", { status: 503, statusText: "Offline" });
  }
}
