// Service Worker fuer die Fussball-Saison-PWA (nur im Browser-Modus registriert).
// Subpath-faehig: alle App-Shell-URLs werden relativ zu self.registration.scope aufgeloest.
// - BUILD_ID wird beim Vite-Build automatisch gestempelt -> jedes Deployment erzeugt einen neuen Cache-Namen
//   und loescht alle alten App-Caches beim activate-Event.
// - Navigation/HTML & WASM-Kern: Network-First mit Offline-Cache-Fallback (niemals altes WASM zu neuem JS).
// - Gehashte Vite-Assets (./assets/): Cache-First.
// - Manifest & Icons: Stale-While-Revalidate.
// - Externe Club-Logos (z. B. thesportsdb.com): Cache-gestuetzt mit sauberem Offline-Fallback.
const BUILD_ID = "__BUILD_ID__";
const HAS_BUILD_ID = BUILD_ID !== "__BUILD_" + "ID__";
const SHELL_CACHE = `saison-pwa-${HAS_BUILD_ID ? BUILD_ID : "dev"}`;
const LOGO_CACHE = "saison-logos-v2";
const CARD_CACHE = "saison-cards-v1";

function withBuildVersion(relPath) {
  return HAS_BUILD_ID ? `${relPath}?v=${encodeURIComponent(BUILD_ID)}` : relPath;
}

const PRECACHE_REL_PATHS = [
  "./",
  "./index.html",
  "./manifest.webmanifest",
  "./favicon.svg",
  "./favicon.ico",
  "./icons/favicon-16x16.png",
  "./icons/favicon-32x32.png",
  "./icons/icon-192.png",
  "./icons/icon-512.png",
  "./icons/icon-512-maskable.png",
  "./icons/apple-touch-icon.png",
  withBuildVersion("./wasm/sim_wasm.js"),
  withBuildVersion("./wasm/sim_wasm_bg.wasm"),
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
      .then((cache) =>
        Promise.all(
          precacheUrls.map(async (url) => {
            const response = await fetch(new Request(url, { cache: "reload" }));
            if (response && response.ok) {
              await cache.put(url, response);
            }
          }),
        ),
      )
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "SKIP_WAITING") {
    self.skipWaiting();
  }
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key !== SHELL_CACHE && key !== LOGO_CACHE && key !== CARD_CACHE)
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

  // Externe API-Abfragen (z. B. GitHub Releases API) niemals cachen oder abfangen.
  if (url.origin !== self.location.origin) {
    if (
      url.hostname === "api.github.com" ||
      url.hostname === "github.com" ||
      url.hostname.endsWith(".githubusercontent.com")
    ) {
      return;
    }
    event.respondWith(handleCrossOrigin(request));
    return;
  }

  const baseUrl = getBaseUrl();
  const basePath = baseUrl.pathname;

  // Service-Worker-Skript selbst immer direkt ueber das Netzwerk aktualisieren.
  if (url.pathname === `${basePath}sw.js`) {
    return;
  }

  // version.json immer frisch ueber das Netzwerk abrufen (niemals aus altem Cache bedienen).
  if (url.pathname === `${basePath}version.json`) {
    event.respondWith(
      fetch(new Request(request, { cache: "no-store" })).catch(
        () => new Response("Offline", { status: 503, statusText: "Offline" }),
      ),
    );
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

  // WASM-Kern (sim_wasm.js, sim_wasm_bg.wasm, snippets): immer Network-First mit Offline-Fallback,
  // damit ein neues JS-Bundle niemals gegen ein veraltetes WASM aus dem Cache laeuft.
  if (url.pathname.startsWith(`${basePath}wasm/`)) {
    event.respondWith(networkFirstAsset(request, SHELL_CACHE));
    return;
  }

  // Gehashte Vite-Assets: Cache-First.
  if (url.pathname.startsWith(`${basePath}assets/`)) {
    event.respondWith(cacheFirst(request, SHELL_CACHE));
    return;
  }

  // Sammelkarten-Medien (./cards/): Videos (Range-Requests / .mp4) direkt ueber Netzwerk streamen,
  // Artworks (.webp/.png) Network-First im dedizierten CARD_CACHE (ohne Precache-Aufblaehung).
  if (url.pathname.startsWith(`${basePath}cards/`)) {
    if (request.headers.has("range") || url.pathname.endsWith(".mp4")) {
      return;
    }
    event.respondWith(networkFirstAsset(request, CARD_CACHE));
    return;
  }

  // Lokale HD-Grafiken (./logos/clubs/, ./logos/competitions/, ./logos/nations/, ./logos/trophies/):
  // Stale-While-Revalidate im persistenten LOGO_CACHE (ohne das Precache-Array aufzublaehen).
  if (url.pathname.startsWith(`${basePath}logos/`)) {
    event.respondWith(staleWhileRevalidate(request, LOGO_CACHE));
    return;
  }

  // Icons, Manifest und uebrige Same-Origin-Dateien: Stale-While-Revalidate.
  event.respondWith(staleWhileRevalidate(request, SHELL_CACHE));
});

async function networkFirstNavigation(request, indexUrl, rootUrl) {
  const cache = await caches.open(SHELL_CACHE);
  try {
    const response = await fetch(request, { cache: "no-cache" });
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

async function networkFirstAsset(request, cacheName) {
  const cache = await caches.open(cacheName);
  try {
    const response = await fetch(request, { cache: "no-cache" });
    if (response && response.ok) {
      cache.put(request, response.clone()).catch(() => {});
    }
    return response;
  } catch {
    return (
      (await cache.match(request)) ||
      (await cache.match(request, { ignoreSearch: true })) ||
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
