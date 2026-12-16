# Fussball Saison

Interaktive Fußball-Saison-Simulation (kein klassischer Manager) für **Windows-Desktop (Tauri 2)** und **Browser / offlinefähige iPad-PWA (WebAssembly)**.

* **Startsaison 2026/27 & EA-SPORTS-FC-27-Spielerwerte:** 8 Ligen (Bundesliga, 2. Bundesliga, Premier League, Championship, LaLiga, LaLiga 2, Serie A, Serie B) + 5 Pokalwettbewerbe (UEFA Champions League, DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia) – insgesamt **180 Klubs** (inkl. **18 CL-Externe**) und **4.958 Spieler** mit realen TheSportsDB-Kadern, Spielplänen, Logos und **EA-SPORTS-FC-27-Detailattributen** (4.320 / 4.958 = **87,13 %** direkt gematcht, 638 deterministischer Fallback, 922 Künstlernamen).
* **11 deutsche Taktik-Positionen & Detailattribute:** `TW`, `IV`, `LV`, `RV`, `DM`, `OM`, `LM`, `RM`, `ST`, `LF`, `RF` (gruppiert in Torwart, Verteidigung, Mittelfeld, Sturm) mit positions-spezifischen Detailwerten (TW: 5 Torwartwerte; Verteidigung: 6 Hauptwerte + 3 Defensive; Mittelfeld: 6 Hauptwerte + 5 Technik; Sturm: 6 Hauptwerte + 5 Angriff), anklickbar im Kader-Modal, Transfermarkt und Datenbank-Editor.
* **Live-Ticker & stärkebasierte Simulation:** Pro Spieltag/Pokalschritt einzelne Spiele auswählen und per Live-Ticker eintragen (Tore mit Minute/Schütze/Vorlage, Elfmeter, Eigentore, Gelbe/Rote Karten, Wechsel, Verletzungen) – alle übrigen Spiele werden stärkebasiert anhand verfügbarer Startelf-Ratings, Heimvorteil, Tagesform, Chancenverwertung, Zweikämpfen und Disziplin simuliert, inkl. detailliertem **Spielbericht**.
* **Sperren & Verletzungen:** Glatte Rote (2–3 Spiele), Gelb-Rot (1 Spiel), 5./10./15. Liga-Gelbe (1 Spiel) und Verletzungen aus Simulation oder Live-Ticker sperren Spieler automatisch aus der Startelf und bauen sich je Vereinsspiel wieder ab.
* **Transfermarkt:** Ligaübergreifende Transfers inkl. aller 18 CL-Externen mit Positions-/Positionsgruppen-Filter, Marktwerten, Budgets und Transferhistorie.
* **Statistik-Center & Saison-Chronik:** Wettbewerbsfilter, KPIs, Top-Scorer, Tore, Vorlagen, Zweikämpfe (mit dynamischer Mindestschwelle), Fairplay/Karten, Team-Statistiken sowie archivierte Meister, Pokalsieger und Auf-/Absteiger.
* **Saisonwechsel & Auf-/Abstieg:** Nahtloser Übergang in Folgesaisons mit direktem Auf-/Abstieg (DE 2, EN/ES/IT 3), Prämien, Spieler-Alterung (+1 Jahr), Stärke-Entwicklung, Karriereenden & Nachwuchs, Berger-Spielplänen und dynamischer CL-Qualifikation.
* **Persistenz & Datenbank-Editor:** Automatisches Speichern (Auto-Save), benannte Spielstand-Slots und portabler `.json`-Export/-Import (Tauri-Dateisystem bzw. Browser-IndexedDB) sowie ein dauerhafter **Datenbank-Editor** (Vorname optional bei Künstlername, Nachname/Künstlername, positionsabhängige Detailwerte 1–99 inkl. „Werte aus Stärke vorschlagen“, Validierung, Reset) für alle 180 Klubs.
* **Design-System:** NVIDIA Dark-First UI (`#000000`/`#1a1a1a`, Akzent `#76b900`, touch-first ≥ 44 px), dokumentiert in [DESIGN.md](DESIGN.md).

> Ausführliche Entwickler-Dokumentation (Setup, Repo-Struktur, Workflows, Datenmodell, API-Referenz, Persistenz, Hinweise für KI-Agenten, Roadmap): **[DEVELOPMENT.md](DEVELOPMENT.md)** · UI-Designsystem: **[DESIGN.md](DESIGN.md)**.

## Architektur

```text
crates/sim-core     reine Rust-Lib (serde + serde_json, kein Tauri/FS/Threads) – WASM-tauglicher Kern
  data/             eingebettete JSON-Daten (leagues, schedules, squads, competitions via build.rs)
  src/model.rs      Liga, Verein, Spieler (11 Positionen), Spiel, Ereignis, Sperre, Verletzung
  src/data.rs       JSON -> Modell, FNV-1a-Stärke/Marktwert, Kadergenerierung, Spielpläne
  src/sim.rs        Startelf-Auswahl, stärkebasierte Simulation (Chancen, Tore, Zweikämpfe, Karten, Verletzungen)
  src/competition.rs Pokale, CL-Ligaphase, K.o.-Auslosung, chronologischer Saison-Kalender (74 Schritte)
  src/season.rs     Saisonabschluss, Auf-/Abstieg, Alterung/Entwicklung/Nachwuchs, Folgesaison-Spielplan
  src/stats.rs      Statistik-Center-Aggregation (KPIs, Spieler- & Team-Ranglisten)
  src/table.rs      Tabelle, Torschützen               src/transfer.rs   Marktsuche, Transferregeln
  src/editor.rs     Datenbank-Editor & Custom-DB-Overlay (Validierung, Live-Sync)
  src/save.rs       versioniertes SaveFile-Format (schema_version: 1, v1-Rückwärtskompatibilität)
  src/state.rs      GameState, Live-Ticker, Spieltag-Abschluss, Sperren-/Verletzungsabbau
  src/api.rs        dispatch / dispatch_with_db (einzige Schnittstelle nach außen)
crates/sim-wasm     wasm-bindgen-Hülle: call(cmd, args_json) -> json (Browser/PWA)
src-tauri           Tauri 2: sim_call + atomare Save-/Custom-DB-Persistenz (<app_data_dir>/{saves,custom-db})
frontend            Svelte 5 + Vite 7 + TypeScript + Tailwind 4 / Skeleton 5
  src/screens/      Setup, Dashboard, Matchday, Transfers, Stats
  src/lib/          Modals (Squad, MatchReport, Save, SeasonEnd, Editor), storage.ts (Tauri/IndexedDB), api/
```

Das Frontend spricht ausschließlich `api.*` (`frontend/src/lib/api`). Welcher Transport dahinter liegt (`__TAURI_INTERNALS__` vorhanden → Tauri, sonst WASM), ist in `transport.ts` gekapselt; Persistenz läuft analog über `frontend/src/lib/storage.ts` (Tauri-Commands auf Desktop, IndexedDB im Browser/PWA). Die vollständige Befehlsliste (`overview`, `catalog`, `new_game`, `matchday`, `submit_match`, `finish_matchday`, `match_report`, `stats_center`, `season_summary`, `advance_season`, `market_search`, `transfer`, `export_save_json`/`import_save_json`, `editor_*`, …) steht in [DEVELOPMENT.md](DEVELOPMENT.md).

## Build / Run

Voraussetzungen: Rust (stable), Node ≥ 20; für Tauri unter Windows WebView2 + MSVC Build Tools.

```powershell
cargo test --workspace                 # alle 56 Workspace-Tests (53 in sim-core, 3 in src-tauri)
npm run setup                          # Frontend-Abhängigkeiten (npm --prefix frontend install)
npm --prefix frontend run check        # Svelte-/TypeScript-Prüfung (0 Fehler)

# Desktop (Tauri 2) – vom Repo-Root aus
node frontend/node_modules/@tauri-apps/cli/tauri.js dev
node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --no-bundle
node frontend/node_modules/@tauri-apps/cli/tauri.js build   # Release-Binary + NSIS- & MSI-Installer
```

**Windows-Release-Installer:** `node frontend/node_modules/@tauri-apps/cli/tauri.js build` erzeugt neben der optimierten Einzel-Binary (`target/release/fussball-saison.exe`) einen deutschsprachigen **NSIS-Installer** (`target/release/bundle/nsis/Fussball Saison_0.1.0_x64-setup.exe`, `installMode: "currentUser"` – Installation **ohne Admin-Rechte**) sowie ein **MSI-Paket** (`target/release/bundle/msi/Fussball Saison_0.1.0_x64_en-US.msi`).

```powershell

# Browser / PWA (ohne Tauri): Kern als WASM bauen, dann Vite starten/bauen
rustup target add wasm32-unknown-unknown
npm run wasm                           # benötigt wasm-pack -> frontend/public/wasm/
npm run dev:web                        # http://localhost:1420
npm run build:web                      # Produktions-Build -> frontend/dist (oder: npm --prefix frontend run build:pwa)
```

PWA: `frontend/public/manifest.webmanifest`, `icons/` und `sw.js` (Service Worker, nur im Produktions-Browser-Build registriert). Alle Pfade sind relativ (`./`), sodass derselbe Build sowohl unter `/` als auch unter einem Subpath (`/<repo>/`) und in Tauri läuft.

## Auf dem iPad installieren (PWA)

Die App läuft im Browser vollständig clientseitig (Rust-Kern als WebAssembly, Spielstände & Editor-Daten in IndexedDB). Für die Offline-Installation auf dem iPad verlangt Safari **HTTPS**.

### Weg A (Empfohlen, dauerhaft mit HTTPS): GitHub Pages

1. Repository nach GitHub pushen (Workflow liegt bereits unter `.github/workflows/deploy-pwa.yml`).
2. In GitHub unter **Settings → Pages → Build and deployment → Source** auf **GitHub Actions** umstellen.
3. Nach dem automatischen Build (oder manuellem Start über *Actions → Deploy PWA to GitHub Pages → Run workflow*) die URL `https://<user>.github.io/<repo>/` auf dem iPad in **Safari** öffnen.
4. Auf das **Teilen**-Symbol tippen → **„Zum Home-Bildschirm“** wählen → Namen bestätigen.
5. Danach startet „Saison-Sim“ im Vollbild-Modus und funktioniert **komplett offline**.

### Weg B: Cloudflare Pages / Netlify

* **Build Command:** `npm --prefix frontend ci && npm --prefix frontend run wasm && npm --prefix frontend run build:web`
* **Publish Directory:** `frontend/dist`
* `frontend/public/_headers` liefert automatisch `Content-Type: application/wasm` für `.wasm`, `no-cache` für `sw.js` & `manifest.webmanifest` sowie langes Caching für `/assets/*`.

### Weg C: Direkt vom Windows-PC

```powershell
# Lokaler Server im WLAN (HTTP zum schnellen Testen)
.\scripts\serve-pwa.ps1

# Sofortiges HTTPS fürs iPad via Cloudflare Quick Tunnel (Service Worker & Offline aktiv)
.\scripts\serve-pwa.ps1 -Tunnel
```

Mit `-Build` wird der WASM- und Web-Build vorher frisch erzeugt. Falls `cloudflared` noch nicht installiert ist, zeigt das Skript den Installationsbefehl (`winget install Cloudflare.cloudflared`).

### Spielstand-Sync Windows ↔ iPad

Über den Button **„Spielstand“** oben rechts lassen sich Spielstände jederzeit als portable `.json`-Datei **exportieren** und auf dem anderen Gerät **importieren** (z. B. über iCloud Drive, AirDrop oder die Dateien-App).

## Datenbasis (Saison 2026/27) & eigene Ligen

* **Verifizierte Ligen & Spielpläne (2026/27):** Alle 8 Ligen (BL 34, 2. BL 34, PL 38, Championship 46, LaLiga 38, LaLiga 2 42, Serie A 38, Serie B 38 Spieltage) sowie 5 Pokale/CL (18 externe CL-Klubs) basieren auf TheSportsDB v2 (`crates/sim-core/data/{leagues,schedules,squads,competitions}/`, per `build.rs` eingebettet).
* **Kader (4.958 Spieler über 180 Klubs):** BL 487, 2. BL 493, PL 552, Championship 657, LaLiga 521, LaLiga 2 557, Serie A 550, Serie B 623, Europa/CL-Externe 518. Alter relativ zum Stichtag `01.08.2026`. **4.320 Spieler (87,13 %)** tragen echte **EA-SPORTS-FC-27-Gesamtstärken & positions-spezifische Detailattribute** (`PlayerAttributes`), die übrigen **638 Spieler (12,87 %)** erhalten deterministisch abgeleitete Werte (FNV-1a-Fallback); **922 Spieler** mit Künstlername (`common_name`) sind mit `first_name = ""`, `last_name = common_name` abgelegt. Vereine mit nur 1 realem Torwart erhalten beim Laden automatisch einen zweiten generierten Torwart.
* **Neue Liga hinzufügen:** Eine neue JSON-Datei `crates/sim-core/data/leagues/NN_name.json` (plus optional `data/schedules/<liga-id>.json` und `data/squads/NN_name.json`) genügt – `build.rs` bettet sie automatisch ein. Details und Formatbeispiele siehe [DEVELOPMENT.md](DEVELOPMENT.md#42-neue-liga-hinzufügen-reine-daten-kein-code).

## Offene Punkte

* **Saisonwechsel:** Relegations-Playoffs und Vertragslaufzeiten fehlen noch.
* **Taktik:** Manuelle Aufstellungs- und Formationswahl fehlt noch (derzeit automatische Startelf nach Verfügbarkeit & Stärke).
* **Pokale:** Einzelspiele statt Hin-/Rückspiel, keine Qualifikationsrunden/Amateurklubs, zufällige Auslosung statt realer Paarungen; Pokal-Torschützen sind im Statistik-Center filterbar, aber noch nicht als eigener Dashboard-Tab.
* **Transfers & Tabelle:** Keine Transferfenster, keine KI-Transfers; Tabellen-Tiebreaker sind Punkte, Tordifferenz, Tore (kein direkter Vergleich).
* **Daten & Qualität:** Vereins-/Spielerstärken und Marktwerte sind deterministisch geschätzt; keine Frontend-Unit-Tests.
