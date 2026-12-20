# Fussball Saison (v0.3.0)

Interaktive Fußball-Saison-Simulation (kein klassischer Manager) für **Windows-Desktop (Tauri 2)** und **Browser / offlinefähige iPad-PWA (WebAssembly)**.

* **Startsaison 2026/27 & EA-SPORTS-FC-27-Spielerwerte:** 14 Ligen (Bundesliga, 2. Bundesliga, Premier League, Championship, LaLiga, LaLiga 2, Serie A, Serie B, Ligue 1, Eredivisie, Danish Superliga, Eliteserien, Primeira Liga, Süper Lig) + 6 Pokalwettbewerbe (UEFA Champions League, UEFA Europa League, DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia) – insgesamt **288 Klubs** (262 Liga-Klubs + **26 CL-/EL-Externe**, 0 Duplikate) und **8.418 Spieler** mit realen TheSportsDB-Kadern, Spielplänen, Logos und **EA-SPORTS-FC-27-Detailattributen** (6.739 / 8.418 = **80,05 %** direkt gematcht, 1.679 deterministischer Fallback). *(Hinweis Norwegen: Es wurde bewusst die norwegische Herren-Top-Liga **Eliteserien** statt der Frauen-Liga „Toppserien“ integriert, damit alle Ligen zu `Men's Football` und UEFA CL/EL kompatibel bleiben.)*
* **11 deutsche Taktik-Positionen & Detailattribute:** `TW`, `IV`, `LV`, `RV`, `DM`, `OM`, `LM`, `RM`, `ST`, `LF`, `RF` (gruppiert in Torwart, Verteidigung, Mittelfeld, Sturm) mit positions-spezifischen Detailwerten (TW: 5 Torwartwerte; Verteidigung: 6 Hauptwerte + 3 Defensive; Mittelfeld: 6 Hauptwerte + 5 Technik; Sturm: 6 Hauptwerte + 5 Angriff), anklickbar im Kader-Modal, Transfermarkt und Datenbank-Editor.
* **Live-Ticker, taktische Aufstellungen, Live-Konferenz-Simulation & Spielbericht:** Pro Spieltag/Pokalschritt einzelne Spiele auswählen und optional vor dem Anpfiff **Startaufstellung & Formation** (`4-3-3`, `4-4-2`, `4-2-3-1`) mit Live-Teamratings (`TW`/`ABW`/`MF`/`ST`/Gesamt), Positions-Passung (100 % Hauptposition, −6 % Nebenposition, −15 % fremde Linie, −35 % Feldspieler im Tor) und Tausch-Dropdown je Slot anpassen – oder direkt im **Live-Ticker** eintragen (Startelf steht oben in den Dropdowns). Beim Abschließen des Spieltags startet eine zentrale **Live-Konferenz-Animation** (`MatchdayLiveModal`, standardmäßig **30 Sekunden pro Halbzeit**, konfigurierbar über `settings.ts`) mit laufendem Minutenzähler oben links, Echtzeit-Spielständen und Tor-/Karten-Highlights, automatischer **Halbzeitpause** (inkl. spoilerfreier 1.-HZ-Ereignisansicht per Klick auf jede Partie), Start-Button für die 2. Hälfte, **Gesamtübersicht aller Ergebnisse** bei Abpfiff und anschließendem Wechsel ins **Liga-Dashboard**. Alle simulierten Spiele basieren stärkebasiert auf verfügbaren Startelf-Ratings, Heimvorteil, Tagesform, Chancenverwertung, Zweikämpfen und Disziplin, inkl. detailliertem **Spielbericht** (mit gespeicherten Startaufstellungen).
* **Sperren & Verletzungen:** Glatte Rote (2–3 Spiele), Gelb-Rot (1 Spiel), 5./10./15. Liga-Gelbe (1 Spiel) und Verletzungen aus Simulation oder Live-Ticker sperren Spieler automatisch aus der Startelf und bauen sich je Vereinsspiel wieder ab.
* **Transfermarkt & Vertragslaufzeiten:** Alle **8.418 Spieler** über **288 Vereine** besitzen realistische Vertragslaufzeiten (`contract_until`, ~15,3 % auslaufende Verträge `bis 2027`) und nach FC-27-Gesamtstärke, Alter und Liga-/Klubniveau kalibrierte Marktwerte (`100 Tsd.–180 Mio. €`). Beim Öffnen des Reiters **Transfermarkt** wird zunächst der aktive **Käufer-Verein** (inkl. Suche/Liga-Filter, Kadergröße & Budget) ausgewählt, ausgegraut im Header fixiert und beim Verlassen des Reiters automatisch zurückgesetzt. Die Vollbreiten-Tabelle bietet **Mehrspalten-Sortierung über den gesamten gefilterten Spielerpool** (`Position`, `Name`, `Alter`, `Stärke`, `Marktwert`, `Vertrag`, `Ablöse`, `Verein` jeweils `asc`/`desc`), Positions-/Positionsgruppen-Filter, Filter **„Nur auslaufende Verträge“**, restlaufzeitabhängige **Ablöse** (`Ablösefrei` = `0 €`, `Auslaufend` ≈ `55 %`, normal `100 %`, ≥ 4 Jahre ≈ `115 %`), direkten **`Kaufen`**-Button je Spielerzeile, aufklappbare Detailansicht mit Cartoon-Portrait und beiden Attribut-Spalten samt Balken, automatischen Neuvertrag nach Kauf (`+3–5 Jahre`), Budgets und Transferhistorie. Transfers gelten ausschließlich im jeweiligen Spielstand (Auto-Save/Slots) und verändern niemals die Basis-/Editor-Datenbank (`CustomDatabase`).
* **Liga-Dashboard, Statistik-Center & Saison-Chronik:** Tabellen, Pokal-/CL-Ansichten und der Reiter **„Ergebnisse“** mit bündigem Scoreboard-Grid, bereinigten **`Bericht`**-Buttons und Pfeil-Navigation (`< X. Spieltag >`) durch alle bisherigen Spieltage bzw. Pokalrunden. Das **Statistik-Center** liefert Wettbewerbsfilter, KPIs, Top-Scorer, Tore, Vorlagen, Zweikämpfe (mit dynamischer Mindestschwelle), Fairplay/Karten, Team-Statistiken sowie archivierte Meister, Pokalsieger und Auf-/Absteiger (ohne Positions-Aufschlüsselung) – inkl. **Player-Cartoon-Grafiken** (`strCartoon` aus TheSportsDB, **3.155 / 8.418 Spieler = 37,48 %**, schlanke CDN-URL-Map mit automatischem Offline-Initialen-Fallback) in der Mannschaftsübersicht (`26×26 px`) und den Spieler-Ranglisten (`40×40 px`).
* **Saisonwechsel, Relegation & Aufstiegs-Playoffs:** Nach allen regulären Spieltagen starten für aktive 1./2.-Liga-Paare automatisch 2 Postseason-Runden – voll spielbar im Live-Ticker (inkl. Startaufstellung) oder per Simulation: **Bundesliga-Relegation** (16. Bundesliga vs. 3. 2. Bundesliga als Hin- & Rückspiel ohne Auswärtstorregel, bei Gesamt-Remis Elfmeterschießen im Rückspiel) sowie **Aufstiegs-Playoffs** der Plätze 3–6 in **Championship**, **LaLiga 2** und **Serie B** (Halbfinale `3. vs. 6.` / `4. vs. 5.` → Finale um den 3. Aufstiegsplatz). Einzel-Ligen ohne 2. Liga wechseln sauber ohne Postseason. Beim Saisonwechsel folgen Prämien, Spieler-Alterung (+1 Jahr), Stärke-Entwicklung, Karriereenden & Nachwuchs (4–5-Jahres-Verträge), automatische Vertragsverlängerungen (+2–4 Jahre) und vereinzelte ablösefreie Vertragsenden (bei garantiertem Mindestkader ≥ 18 Spieler / 2 TW), Berger-Spielpläne für alle 14 Ligen und dynamische CL- & Europa-League-Qualifikation.
* **Persistenz & Datenbank-Editor:** Automatisches Speichern (Auto-Save), benannte Spielstand-Slots und portabler `.json`-Export/-Import (Tauri-Dateisystem bzw. Browser-IndexedDB) sowie ein dauerhafter **Datenbank-Editor** (Vorname optional bei Künstlername, Nachname/Künstlername, positionsabhängige Detailwerte 1–99 inkl. „Werte aus Stärke vorschlagen“, Validierung, Reset) für alle 288 Klubs.
* **Historische Turniere (WM & EM ab 1998, eigenständiger Modus):** Komplett vom Liga-Spielstand isolierter Spielmodus für **15 historische Welt- und Europameisterschaften** mit Originalteams, Originalgruppen, Original-Gruppenspielplänen (**OpenFootball**: `openfootball/world-cup` & `openfootball/euro`) und **vollständigen Nationalteam-Kadern für alle 408 Teams (9.716 Spieler-Einträge / 6.097 einzigartige Spieler)** inkl. 11 deutschen Positionen, EA-FC-27-Detailwerten und Porträtbildern (**86,6 % Eintrag-Abdeckung / 4.962 einzigartige Porträts** aus TheSportsDB-Cartoons & Wikimedia Commons; Quellen: Wikipedia MediaWiki API für WM 1998–2022 & EM 2000–2024 sowie `players_fc27.csv` + Wikipedia-Nationalteams für WM 2026): **8 Weltmeisterschaften** (`1998`, `2002`, `2006`, `2010`, `2014`, `2018`, `2022` im 32-Team-Format sowie `2026` im 48-Team-Format mit Sechzehntelfinale) und **7 Europameisterschaften** (`2000`, `2004`, `2008`, `2012` im 16-Team-Format sowie `2016`, `2020`, `2024` im 24-Team-Format inkl. Wertung der 4 besten Gruppendritten). Alle Nationalteams sind klickbar (Kader-Modal mit aufklappbaren Spielerwerten & Porträt), simulierte Spiele erzeugen echte Torschützen, Vorlagen, Karten und eine Turnier-Torschützenliste; eigener Auto-Save (`tournament-autosave.json` bzw. IndexedDB `tournament_autosave`).
* **Achievements & Sammelkarten (39 versteckte Slots, spielstandübergreifend):** Zentrales Sammelalbum (`Sammelkarten 0/39` im Header) mit 39 vorbereiteten versteckten Achievements (`crates/sim-core/data/achievements/catalog.json`) und je einer exklusiven digitalen Sammelkarte (`Common`/`Rare`/`Epic`/`Legend`, Detail-Inspektor & Unlock-Toast). Der Fortschritt wird spielstandübergreifend auf Profil-Ebene persistiert (`<app_data_dir>/profile/achievements.json` in Tauri bzw. IndexedDB-Store `achievements` im Browser/PWA). Die finalen 39 Auslösebedingungen und Karten-Artworks (`frontend/public/cards/`) werden später rein datengetrieben ergänzt.
* **Barrierefreiheit, Tastaturbedienung, UX & Mobile-Feinschliff (v0.2.4):** Automatischer Scroll-Reset & Fokus-Management bei allen Ansichts- und Tab-Wechseln, vollständige Focus-Trap mit Fokus-Rückkehr im Sammelkarten-Detailmodal, kontrastreicher `#76b900`-Fokusrahmen für `<select>` und alle Formularfelder, 2-Schritt-Kaufbestätigung + stets sichtbares Transfer-Feedback-Banner (inkl. Restbudget) im Transfermarkt, Live-Suche mit zugänglichem Label, lokal gebündelte Wettbewerbslogos (`frontend/public/logos/competitions/` – inkl. Bundesliga & 2. Bundesliga offline & gestochen scharf), einheitliche deutsche Zahlenformate (`94,1 Mio. €`) & Singular/Plural-Grammatik, `prefers-reduced-motion`-Respektierung + Button „2. Halbzeit überspringen (Abpfiff)“ in der Live-Konferenz, Auto-Scroll bei Editor-Validierungsfehlern, vergrößerte Touch- & Klickziele (`≥ 36–44 px`, Kontrast `> 7:1`) sowie pragmatische Smartphone-Fixes (`< 640 px`: statischer Header ohne Tab-Überlappung, Spieltag ohne Horizontal-Overflow, einspaltig lesbare Spieler-Detailkarten bei vollem Fokus auf Tablet/iPad `768 px+` & Desktop).
* **PWA-Cache- & Dashboard-Hotfix (v0.2.5):** Behebt `Unbekannter Befehl 'played_rounds'` und leere Liga-Tabellen bei PWA-Updates durch automatische Build-Versionierung des Service-Worker-Caches (`saison-pwa-<version>-<wasmSha8>-<stamp>`), striktes **Network-First** für Navigation & `/wasm/*` (inkl. `cache: "reload"` beim Precache), WASM-Cache-Busting (`?v=<BUILD_ID>`) + einmalige Selbstheilung bei veraltetem WASM in `transport.ts` sowie resilientes Laden per `Promise.allSettled` im Liga-Dashboard (`Dashboard.svelte`).
* **Lokale HD-Vereins-, Wettbewerbs-, Nationalverbands- & Pokal-Grafiken (FM27-Grafik-Integration M1 & M2):** Alle **288 Klubs** (`frontend/public/logos/clubs/<fm27_id>.png`, 25,94 MiB), alle **20 Wettbewerbe** (`frontend/public/logos/competitions/<comp_id>.png`, 1,43 MiB), **82 / 83 Nationalverbände** aller 15 historischen WM-/EM-Turniere & 10 Liga-Länder (`frontend/public/logos/nations/<code>.png`, 7,68 MiB; historisches `SCG`/Serbien & Montenegro fällt sauber auf das FIFA-3-Buchstaben-Badge zurück) sowie alle **22 / 22 Pokale & Meisterschalen** (`frontend/public/logos/trophies/<comp_id>.png`, 1,83 MiB – alle 14 Ligen, 6 Pokale sowie FIFA WM-Pokal & UEFA EM-Pokal) werden als 1:1 verlustfrei eingebundene HD-PNGs lokal über relative Pfade (`./logos/...`) ausgeliefert – offlinefähig in Tauri & GitHub-Pages-PWA (via `LOGO_CACHE = "saison-logos-v2"` Stale-While-Revalidate in `sw.js`). Reproduzierbare Nur-Lese-Skripte unter `scripts/fm27_db_extract.py`, `scripts/sync_fm27_logos.py`, `scripts/sync_fm27_nations_trophies.py` und `scripts/fm27_id_map.json`.
* **Optionales DLC-Grafikpaket-System – FM27 HD-Spielerbilder (M3) & FM27 HD-Trikots (M4):** Über den Header-Button **`Grafik-DLC`** im Hauptmenü lassen sich beide optionalen Pakete unabhängig voneinander verlustfrei (`ZIP_STORED`, 1:1 Original-PNGs) importieren – ohne das Git-Repository aufzublähen (`dlc-builds/` liegt in `.gitignore`, nur kompakte JSON-Mappings `playerFmIds.json` und `clubKits.json` liegen im Repo):
  * **`FM27 HD-Spielerbilder` (`player-faces`):** **7.999 / 8.418 Spieler (95,02 %)**, 7.932 einzigartige Original-PNGs (**232,82 MiB** PNG / **233,71 MiB** ZIP; Bau via `python scripts/build_fm27_player_dlc.py`). Ohne DLC greift nahtlos der bisherige Fallback (TheSportsDB-Cartoons & Initialen).
  * **`FM27 HD-Trikots` (`club-kits`):** **108 / 288 Klubs (37,50 %; 108 Heim- & 108 Auswärtstrikots)**, 216 Original-PNGs (**116,18 MiB** PNG / **116,20 MiB** ZIP; Bau via `python scripts/build_fm27_kits_dlc.py`), dezent im **Kader-Modal** (Heim & Auswärts im Vereins-Header) sowie im **Spielbericht-Header** (Heim- vs. Auswärtstrikot). Ohne installiertes Paket werden Trikot-Slots vollständig sauber ausgeblendet (0 Fehler, 0 kaputte Bilder).
  * **Transport, Persistenz & Download (GitHub Release `v0.3.0`):** Auf **Tauri-Desktop** entpackt `dlc_import_zip` (oder `dlc_import_local_dir` direkt aus `K:\Football_Data\Player` bzw. `K:\Football_Data\Kits`) nach `<app_data_dir>/dlc/<pack_id>/` und liefert über `dlc://` (`http://dlc.localhost/...` unter Windows WebView2) mit striktem Path-Traversal-Schutz aus; im **Browser / auf dem iPad (PWA)** importiert die App dieselben `.zip`-Dateien in die eigene IndexedDB `fussball_saison_dlc`. Da DLCs strikt getrennt vom Programmordner gespeichert werden (`<app_data_dir>/dlc/` bzw. IndexedDB `fussball_saison_dlc`), **bleiben sie bei App- und PWA-Updates vollständig erhalten** und müssen nicht neu importiert werden. Beide optionalen DLC-ZIPs (`fussball-saison-player-faces-dlc.zip` und `fussball-saison-club-kits-dlc.zip`) stehen direkt als Assets auf dem **GitHub Release `v0.3.0`** zum Download bereit.

### Grafik- & DLC-Größenübersicht (alle 6 Kategorien)

| Kategorie | Ziel | Abdeckung | Dateien | PNG-Größe | ZIP-Größe (`ZIP_STORED`) |
|---|---|---:|---:|---:|---:|
| Vereinslogos (`clubs`) | Basis-App (`public/logos/`) | 288 / 288 (100 %) | 288 | 25,94 MiB | – (im Repo/Build) |
| Wettbewerbslogos (`competitions`) | Basis-App (`public/logos/`) | 20 / 20 (100 %) | 20 | 1,43 MiB | – (im Repo/Build) |
| Nationalverbände (`nations`) | Basis-App (`public/logos/`) | 82 / 83 (98,8 %) | 82 | 7,68 MiB | – (im Repo/Build) |
| Pokale & Meisterschalen (`trophies`) | Basis-App (`public/logos/`) | 22 / 22 (100 %) | 22 | 1,83 MiB | – (im Repo/Build) |
| **Summe Basis-App** | **Lokal in Tauri & PWA** | **412 Assets** | **412** | **36,88 MiB** | **–** |
| Spielerbilder (`player-faces`) | Optionales DLC (`dlc-builds/`) | 7.999 / 8.418 (95,02 %) | 7.932 | 232,82 MiB | 233,71 MiB |
| Heim- & Auswärtstrikots (`club-kits`) | Optionales DLC (`dlc-builds/`) | 108 / 288 Klubs (37,50 %) | 216 | 116,18 MiB | 116,20 MiB |
| **Summe Optionale DLCs** | **GitHub-Release-Assets** | **2 Pakete** | **8.148** | **349,00 MiB** | **349,91 MiB** |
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
  src/tournaments.rs Eigenständige Turnier-Engine (Historische WM & EM ab 1998, OpenFootball, isoliert von GameState)
  src/achievements.rs Spielstandübergreifendes 39-Slot-Achievement- & Sammelkarten-System (`data/achievements/catalog.json`)
  src/api.rs        dispatch / dispatch_with_db / dispatch_tournament / dispatch_achievements
crates/sim-wasm     wasm-bindgen-Hülle: call(cmd, args_json) -> json (Browser/PWA)
src-tauri           Tauri 2: sim_call + atomare Save-/Custom-DB-/Turnier-/Profil-Persistenz (<app_data_dir>/{saves,custom-db,profile})
frontend            Svelte 5 + Vite 7 + TypeScript + Tailwind 4 / Skeleton 5
  src/screens/      Setup, Dashboard, Matchday, Transfers, Stats, HistoricalTournaments
  src/lib/          Modals (Squad, Lineup, MatchReport, MatchdayLive, Save, SeasonEnd, Editor, Achievements), AchievementToast, settings.ts, storage.ts (Tauri/IndexedDB), api/
```

Das Frontend spricht ausschließlich `api.*` (`frontend/src/lib/api`). Welcher Transport dahinter liegt (`__TAURI_INTERNALS__` vorhanden → Tauri, sonst WASM), ist in `transport.ts` gekapselt; Persistenz läuft analog über `frontend/src/lib/storage.ts` (Tauri-Commands auf Desktop, IndexedDB im Browser/PWA). Die vollständige Befehlsliste (`overview`, `catalog`, `new_game`, `matchday`, `submit_match`, `finish_matchday`, `step_results`, `match_report`, `stats_center`, `season_summary`, `advance_season`, `market_search`, `transfer`, `export_save_json`/`import_save_json`, `editor_*`, …) steht in [DEVELOPMENT.md](DEVELOPMENT.md).

## Build / Run

Voraussetzungen: Rust (stable), Node ≥ 20; für Tauri unter Windows WebView2 + MSVC Build Tools.

```powershell
cargo test --workspace                 # alle 93+ Workspace-Tests (sim-core & src-tauri)
npm run setup                          # Frontend-Abhängigkeiten (npm --prefix frontend install)
npm --prefix frontend run check        # Svelte-/TypeScript-Prüfung (0 Fehler)

# Desktop (Tauri 2) – vom Repo-Root aus
node frontend/node_modules/@tauri-apps/cli/tauri.js dev
node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --no-bundle
node frontend/node_modules/@tauri-apps/cli/tauri.js build   # Release-Binary + NSIS- & MSI-Installer
```

**Windows-Release-Installer:** `node frontend/node_modules/@tauri-apps/cli/tauri.js build` erzeugt neben der optimierten Einzel-Binary (`target/release/fussball-saison.exe`) einen deutschsprachigen **NSIS-Installer** (`target/release/bundle/nsis/Fussball Saison_0.3.0_x64-setup.exe`, `installMode: "currentUser"` – Installation **ohne Admin-Rechte**) sowie ein **MSI-Paket** (`target/release/bundle/msi/Fussball Saison_0.3.0_x64_en-US.msi`).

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

* **Verifizierte Ligen & Spielpläne (2026/27):** Alle 14 Ligen (BL 34, 2. BL 34, PL 38, Championship 46, LaLiga 38, LaLiga 2 42, Serie A 38, Serie B 38, Ligue 1 34, Eredivisie 34, Danish Superliga 22, Eliteserien 30, Primeira Liga 34, Süper Lig 34 Spieltage) sowie 6 Pokale/Europapokale (UEFA Champions League, UEFA Europa League, DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia; 26 externe CL-/EL-Klubs) basieren auf TheSportsDB v2 (`crates/sim-core/data/{leagues,schedules,squads,competitions}/`, per `build.rs` eingebettet).
* **Kader (8.418 Spieler über 288 Klubs):** 14 Ligen (262 Klubs) + `15_europa.json` (26 CL-/EL-Externe, strikt dedupliziert). Alter relativ zum Stichtag `01.08.2026`. **6.739 Spieler (80,05 %)** tragen echte **EA-SPORTS-FC-27-Gesamtstärken & positions-spezifische Detailattribute** (`PlayerAttributes`), die übrigen **1.679 Spieler (19,95 %)** erhalten deterministisch abgeleitete Werte (FNV-1a-Fallback); Spieler mit Künstlername (`common_name`) sind mit `first_name = ""`, `last_name = common_name` abgelegt. Vereine mit nur 1 realem Torwart oder sehr kleinem API-Kader werden beim Laden automatisch auf ≥ 2 Torhüter, alle Feldspieler-Linien und ≥ 18 Spieler aufgefüllt.
* **Neue Liga hinzufügen:** Eine neue JSON-Datei `crates/sim-core/data/leagues/NN_name.json` (plus optional `data/schedules/<liga-id>.json` und `data/squads/NN_name.json`) genügt – `build.rs` bettet sie automatisch ein. Details und Formatbeispiele siehe [DEVELOPMENT.md](DEVELOPMENT.md#42-neue-liga-hinzufügen-reine-daten-kein-code).
* **39 Achievements & Sammelkarten befüllen:** Alle 39 Slots liegen zentral in `crates/sim-core/data/achievements/catalog.json` (derzeit `condition: { "type": "unconfigured" }`, damit im Spielbetrieb noch nichts versehentlich auslöst). Zum Aktivieren genügt es, pro Slot `title`, `description`, optional `hint`, `condition` (z. B. `matches_simulated`, `goals_in_single_match`, `transfers_completed`, `single_transfer_fee_at_least`, `seasons_completed`, `tournament_completed` oder `custom_flag`) sowie die Kartenmetadaten auszufüllen und die zugehörigen Karten-Artworks unter `frontend/public/cards/card_01.png` … `card_39.png` abzulegen (`card.artwork_path`: `"cards/card_01.png"`). Details siehe [DEVELOPMENT.md](DEVELOPMENT.md).

## Offene Punkte

* **Taktik:** Individuelle Spielanweisungen / Pressing-Regler und In-Game-Wechselvorschläge fehlen noch (optionale Startaufstellung & Formationen `4-3-3`, `4-4-2`, `4-2-3-1` sowie Relegation & Aufstiegs-Playoffs sind integriert).
* **Pokale:** Einzelspiele statt Hin-/Rückspiel, keine Qualifikationsrunden/Amateurklubs, zufällige Auslosung statt realer Paarungen; Pokal-Torschützen sind im Statistik-Center filterbar, aber noch nicht als eigener Dashboard-Tab.
* **Transfers & Tabelle:** Keine Transferfenster, keine KI-Transfers; Tabellen-Tiebreaker sind Punkte, Tordifferenz, Tore (kein direkter Vergleich).
* **Daten & Qualität:** Vereins-/Spielerstärken und Marktwerte sind deterministisch geschätzt; keine Frontend-Unit-Tests.
