# Fussball Saison (v0.5.0)

Interaktive Fußball-Saison-Simulation (kein klassischer Manager) für **Windows-Desktop (Tauri 2)** und **Browser / offlinefähige iPad-PWA (WebAssembly)**.

* **Startsaison 2026/27 & EA-SPORTS-FC-27-Spielerwerte:** 20 Ligen (Bundesliga, 2. Bundesliga, Premier League, Championship, LaLiga, LaLiga 2, Serie A, Serie B, Ligue 1, Eredivisie, Danish Superliga, Eliteserien, Primeira Liga, Süper Lig, **Jupiler Pro League**, **Chance Liga**, **Super League 1**, **Admiral Bundesliga**, **Scottish Premiership**, **Ekstraklasa**) + 6 Pokalwettbewerbe (UEFA Champions League, UEFA Europa League, DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia) – insgesamt **26 Wettbewerbe**, **363 Klubs** (352 Liga-Klubs + **11 CL-/EL-Externe**, 0 Duplikate) und **10.480 Spieler** mit realen Kadern, Spielplänen, HD-Logos und **EA-SPORTS-FC-27-Detailattributen** (Belgien, Österreich, Schottland & Polen 100 % direkt aus `players_fc27.csv`; Tschechien & Griechenland mit FC27-Topklubs + realen 2026/27-Kadern aus Wikipedia/FM27 kalibriert). *(Hinweis Norwegen: Es wurde bewusst die norwegische Herren-Top-Liga **Eliteserien** statt der Frauen-Liga „Toppserien“ integriert, damit alle Ligen zu `Men's Football` und UEFA CL/EL kompatibel bleiben.)*
* **11 deutsche Taktik-Positionen & Detailattribute:** `TW`, `IV`, `LV`, `RV`, `DM`, `OM`, `LM`, `RM`, `ST`, `LF`, `RF` (gruppiert in Torwart, Verteidigung, Mittelfeld, Sturm) mit positions-spezifischen Detailwerten (TW: 5 Torwartwerte; Verteidigung: 6 Hauptwerte + 3 Defensive; Mittelfeld: 6 Hauptwerte + 5 Technik; Sturm: 6 Hauptwerte + 5 Angriff), anklickbar im Kader-Modal, Transfermarkt und Datenbank-Editor.
* **Eigene Live-Simulation, taktische Aufstellungen, Live-Konferenz-Simulation & Spielbericht:** Pro Spieltag/Pokalschritt einzelne Spiele über das minimalistische User-Icon auswählen, im kompakten Vor-Anpfiff-Panel optional **Startaufstellung & Formation** (`4-3-3`, `4-4-2`, `4-2-3-1`) mit Live-Teamratings (`TW`/`ABW`/`MF`/`ST`/Gesamt), Positions-Passung (100 % Hauptposition, −6 % Nebenposition, −15 % fremde Linie, −35 % Feldspieler im Tor) und Tausch-Dropdown je Slot anpassen und per **`Anpfiff`** das nicht wegklickbare **Live-Simulations-Popup** (`ManualMatchModal`) starten, in dem Tore, Karten, Wechsel, Verletzungen sowie ggf. K.-o.-Elfmeterschießen erfasst und ausschließlich per **`Abpfiff`** gespeichert werden (Startelf steht oben in den Dropdowns). Beim Abschließen des Spieltags startet eine zentrale **Live-Konferenz-Animation** (`MatchdayLiveModal`, standardmäßig **30 Sekunden pro Halbzeit**, konfigurierbar über `settings.ts`) mit laufendem Minutenzähler oben links, Echtzeit-Spielständen und Tor-/Karten-Highlights, automatischer **Halbzeitpause** (inkl. spoilerfreier 1.-HZ-Ereignisansicht per Klick auf jede Partie), Start-Button für die 2. Hälfte, **Gesamtübersicht aller Ergebnisse** bei Abpfiff und anschließendem Wechsel ins **Liga-Dashboard**. Alle simulierten Spiele basieren stärkebasiert auf verfügbaren Startelf-Ratings, Heimvorteil, Tagesform, Chancenverwertung, Zweikämpfen und Disziplin, inkl. detailliertem **Spielbericht** (mit gespeicherten Startaufstellungen).
* **Sperren & Verletzungen:** Glatte Rote (2–3 Spiele), Gelb-Rot (1 Spiel), 5./10./15. Liga-Gelbe (1 Spiel) und Verletzungen aus Simulation oder Live-Ticker sperren Spieler automatisch aus der Startelf und bauen sich je Vereinsspiel wieder ab.
* **Transfermarkt, Vertragslaufzeiten & Klub-Finanzmodell:** Alle **10.480 Spieler** über **363 Vereine** besitzen realistische Vertragslaufzeiten (`contract_until`, ~15,3 % auslaufende Verträge `bis 2027`) und nach FC-27-Gesamtstärke, Alter und Liga-/Klubniveau kalibrierte Marktwerte (`100 Tsd.–180 Mio. €`). Unabhängig von Transfers verdienen oder verlieren Vereine über das **Klub-Finanzmodell** (`crates/sim-core/src/finances.rs`) nach jedem gespielten Match (Liga, Pokal, CL & EL) automatisch Budget: laufende Gehalts-/Spielbetriebskosten (~1,15 % der gewichteten Klub-/Kader-Basis pro Spieltag) stehen Heimspiel-Einnahmen (~42 % + Prestige-Bonus) und Ergebnis-Prämien (Sieg deutlich positiv, Remis 35 %, Niederlage 0 €; `CL > EL > Pokal > Top-Liga > 2. Liga`) gegenüber. Zum Saisonwechsel ersetzen platzierungs- und erfolgsabhängige TV-, Meister-, Aufstiegs- und Pokal-/Europapokalprämien die frühere Pauschale; das **Kader-Modal** zeigt den operativen Saison-Saldo samt Einnahmen, Kosten & Transferbilanz. Beim Öffnen des Reiters **Transfermarkt** wird zunächst der aktive **Käufer-Verein** (inkl. Suche/Liga-Filter, Kadergröße & Budget) ausgewählt, ausgegraut im Header fixiert und beim Verlassen des Reiters automatisch zurückgesetzt. Die Vollbreiten-Tabelle bietet **Mehrspalten-Sortierung über den gesamten gefilterten Spielerpool** (`Position`, `Name`, `Alter`, `Stärke`, `Marktwert`, `Vertrag`, `Ablöse`, `Verein` jeweils `asc`/`desc`), Positions-/Positionsgruppen-Filter, Filter **„Nur auslaufende Verträge“**, restlaufzeitabhängige **Ablöse** (`Ablösefrei` = `0 €`, `Auslaufend` ≈ `55 %`, normal `100 %`, ≥ 4 Jahre ≈ `115 %`), direkten **`Kaufen`**-Button je Spielerzeile, aufklappbare Detailansicht mit Cartoon-Portrait und beiden Attribut-Spalten samt Balken, automatischen Neuvertrag nach Kauf (`+3–5 Jahre`), Budgets und Transferhistorie. Transfers gelten ausschließlich im jeweiligen Spielstand (Auto-Save/Slots) und verändern niemals die Basis-/Editor-Datenbank (`CustomDatabase`).
* **Liga-Dashboard, Statistik-Center & Saison-Chronik:** Tabellen, Pokal-/CL-Ansichten und der Reiter **„Ergebnisse“** mit bündigem Scoreboard-Grid, bereinigten **`Bericht`**-Buttons und Pfeil-Navigation (`< X. Spieltag >`) durch alle bisherigen Spieltage bzw. Pokalrunden. Das **Statistik-Center** liefert Wettbewerbsfilter, KPIs, Top-Scorer, Tore, Vorlagen, Zweikämpfe (mit dynamischer Mindestschwelle), Fairplay/Karten, Team-Statistiken sowie archivierte Meister, Pokalsieger und Auf-/Absteiger (ohne Positions-Aufschlüsselung) – inkl. **Player-Cartoon-Grafiken** (`strCartoon` aus TheSportsDB, **3.158 / 10.480 Spieler = 30,13 %**, 3.175 Einträge in `playerCartoons.json`, schlanke CDN-URL-Map mit automatischem Offline-Initialen-Fallback) in der Mannschaftsübersicht (`26×26 px`) und den Spieler-Ranglisten (`40×40 px`).
* **Saisonwechsel, Relegation & Aufstiegs-Playoffs:** Nach allen regulären Spieltagen starten für aktive 1./2.-Liga-Paare automatisch 2 Postseason-Runden – voll spielbar im Live-Ticker (inkl. Startaufstellung) oder per Simulation: **Bundesliga-Relegation** (16. Bundesliga vs. 3. 2. Bundesliga als Hin- & Rückspiel ohne Auswärtstorregel, bei Gesamt-Remis Elfmeterschießen im Rückspiel) sowie **Aufstiegs-Playoffs** der Plätze 3–6 in **Championship**, **LaLiga 2** und **Serie B** (Halbfinale `3. vs. 6.` / `4. vs. 5.` → Finale um den 3. Aufstiegsplatz). Einzel-Ligen ohne 2. Liga wechseln sauber ohne Postseason. Beim Saisonwechsel folgen Prämien, Spieler-Alterung (+1 Jahr), Stärke-Entwicklung, Karriereenden & Nachwuchs (4–5-Jahres-Verträge), automatische Vertragsverlängerungen (+2–4 Jahre) und vereinzelte ablösefreie Vertragsenden (bei garantiertem Mindestkader ≥ 18 Spieler / 2 TW), Berger-Spielpläne für alle 20 Ligen und dynamische CL- & Europa-League-Qualifikation.
* **Persistenz & Datenbank-Editor:** Automatisches Speichern (Auto-Save), benannte Spielstand-Slots und portabler `.json`-Export/-Import (Tauri-Dateisystem bzw. Browser-IndexedDB) sowie ein dauerhafter **Datenbank-Editor** (Vorname optional bei Künstlername, Nachname/Künstlername, positionsabhängige Detailwerte 1–99 inkl. „Werte aus Stärke vorschlagen“, Validierung, Reset) für alle 363 Klubs.
* **Historische Turniere (WM & EM ab 1998, eigenständiger Modus):** Komplett vom Liga-Spielstand isolierter Spielmodus für **15 historische Welt- und Europameisterschaften** mit Originalteams, Originalgruppen, Original-Gruppenspielplänen (**OpenFootball**: `openfootball/world-cup` & `openfootball/euro`) und **vollständigen Nationalteam-Kadern für alle 408 Teams (9.716 Spieler-Einträge / 6.097 einzigartige Spieler)** inkl. 11 deutschen Positionen, EA-FC-27-Detailwerten und Porträtbildern (**86,6 % Eintrag-Abdeckung / 4.962 einzigartige Porträts** aus TheSportsDB-Cartoons & Wikimedia Commons; Quellen: Wikipedia MediaWiki API für WM 1998–2022 & EM 2000–2024 sowie `players_fc27.csv` + Wikipedia-Nationalteams für WM 2026): **8 Weltmeisterschaften** (`1998`, `2002`, `2006`, `2010`, `2014`, `2018`, `2022` im 32-Team-Format sowie `2026` im 48-Team-Format mit Sechzehntelfinale) und **7 Europameisterschaften** (`2000`, `2004`, `2008`, `2012` im 16-Team-Format sowie `2016`, `2020`, `2024` im 24-Team-Format inkl. Wertung der 4 besten Gruppendritten). Alle Nationalteams sind klickbar (Kader-Modal mit aufklappbaren Spielerwerten & Porträt), simulierte Spiele erzeugen echte Torschützen, Vorlagen, Karten und eine Turnier-Torschützenliste; eigener Auto-Save (`tournament-autosave.json` bzw. IndexedDB `tournament_autosave`).
* **Achievements & Sammelkarten (39 versteckte Slots, spielstandübergreifend):** Zentrales Sammelalbum (`Sammelkarten 0/39` im Header) mit 39 vorbereiteten versteckten Achievements (`crates/sim-core/data/achievements/catalog.json`) und je einer exklusiven digitalen Sammelkarte (`Common`/`Rare`/`Epic`/`Legend`, Detail-Inspektor & Unlock-Toast). Der Fortschritt wird spielstandübergreifend auf Profil-Ebene persistiert (`<app_data_dir>/profile/achievements.json` in Tauri bzw. IndexedDB-Store `achievements` im Browser/PWA). Die finalen 39 Auslösebedingungen und Karten-Artworks (`frontend/public/cards/`) werden später rein datengetrieben ergänzt.
* **Barrierefreiheit, Tastaturbedienung, UX & Mobile-Feinschliff (v0.2.4):** Automatischer Scroll-Reset & Fokus-Management bei allen Ansichts- und Tab-Wechseln, vollständige Focus-Trap mit Fokus-Rückkehr im Sammelkarten-Detailmodal, kontrastreicher `#76b900`-Fokusrahmen für `<select>` und alle Formularfelder, 2-Schritt-Kaufbestätigung + stets sichtbares Transfer-Feedback-Banner (inkl. Restbudget) im Transfermarkt, Live-Suche mit zugänglichem Label, lokal gebündelte Wettbewerbslogos (`frontend/public/logos/competitions/` – inkl. Bundesliga & 2. Bundesliga offline & gestochen scharf), einheitliche deutsche Zahlenformate (`94,1 Mio. €`) & Singular/Plural-Grammatik, `prefers-reduced-motion`-Respektierung + Button „2. Halbzeit überspringen (Abpfiff)“ in der Live-Konferenz, Auto-Scroll bei Editor-Validierungsfehlern, vergrößerte Touch- & Klickziele (`≥ 36–44 px`, Kontrast `> 7:1`) sowie pragmatische Smartphone-Fixes (`< 640 px`: statischer Header ohne Tab-Überlappung, Spieltag ohne Horizontal-Overflow, einspaltig lesbare Spieler-Detailkarten bei vollem Fokus auf Tablet/iPad `768 px+` & Desktop).
* **PWA-Cache- & Dashboard-Hotfix (v0.2.5):** Behebt `Unbekannter Befehl 'played_rounds'` und leere Liga-Tabellen bei PWA-Updates durch automatische Build-Versionierung des Service-Worker-Caches (`saison-pwa-<version>-<wasmSha8>-<stamp>`), striktes **Network-First** für Navigation & `/wasm/*` (inkl. `cache: "reload"` beim Precache), WASM-Cache-Busting (`?v=<BUILD_ID>`) + einmalige Selbstheilung bei veraltetem WASM in `transport.ts` sowie resilientes Laden per `Promise.allSettled` im Liga-Dashboard (`Dashboard.svelte`).
* **Lokale HD-Vereins-, Wettbewerbs-, Nationalverbands- & Pokal-Grafiken (FM27-Grafik-Integration M1 & M2):** Alle **363 Klubs** (`frontend/public/logos/clubs/<fm27_id>.png`, 33,60 MiB), alle **26 Wettbewerbe** (`frontend/public/logos/competitions/<comp_id>.png`, 1,80 MiB), **82 / 83 Nationalverbände** aller 15 historischen WM-/EM-Turniere & 16 Liga-Länder (`frontend/public/logos/nations/<code>.png`, 7,68 MiB; historisches `SCG`/Serbien & Montenegro fällt sauber auf das FIFA-3-Buchstaben-Badge zurück) sowie alle **28 / 28 Pokale & Meisterschalen** (`frontend/public/logos/trophies/<comp_id>.png`, 2,42 MiB – alle 20 Ligen, 6 Pokale sowie FIFA WM-Pokal & UEFA EM-Pokal) werden als 1:1 verlustfrei eingebundene HD-PNGs lokal über relative Pfade (`./logos/...`) ausgeliefert – offlinefähig in Tauri & GitHub-Pages-PWA (via `LOGO_CACHE = "saison-logos-v2"` Stale-While-Revalidate in `sw.js`). Reproduzierbare Nur-Lese-Skripte unter `scripts/fm27_db_extract.py`, `scripts/sync_fm27_logos.py`, `scripts/sync_fm27_nations_trophies.py` und `scripts/fm27_id_map.json`.
* **Optionales Grafik- & Stadion-Audio-DLC-System (`player-faces`, `club-kits`, `club-anthems`, `club-chants`):** Über **`Einstellungen`** (oder **`Grafik-DLC`** im Hauptmenü) lassen sich alle vier optionalen Pakete unabhängig voneinander verlustfrei (`ZIP_STORED`) installieren – ohne das Git-Repository aufzublähen (`dlc-builds/` liegt in `.gitignore`, nur kompakte JSON-Mappings `playerFmIds.json`, `clubKits.json` und `clubAudio.json` liegen im Repo):
  * **`FM27 HD-Spielerbilder` (`player-faces`):** **9.407 / 10.480 Spieler (89,76 %)**, 9.305 einzigartige Original-PNGs (**272,99 MiB** PNG / **274,03 MiB** ZIP; Bau via `python scripts/build_fm27_player_dlc.py`). Ohne DLC greift nahtlos der bisherige Fallback (TheSportsDB-Cartoons & Initialen).
  * **`FM27 HD-Trikots` (`club-kits`):** **127 / 363 Klubs (34,99 %; 127 Heim- & 127 Auswärtstrikots)**, 254 Original-PNGs (**136,88 MiB** PNG / **136,90 MiB** ZIP; Bau via `python scripts/build_fm27_kits_dlc.py`), dezent im **Kader-Modal** (Heim & Auswärts im Vereins-Header) sowie im **Spielbericht-Header** (Heim- vs. Auswärtstrikot). Ohne installiertes Paket werden Trikot-Slots vollständig sauber ausgeblendet (0 Fehler, 0 kaputte Bilder).
  * **`Stadion-Hymnen & SFX` (`club-anthems`):** **181 / 363 Klubs** mit Vereins- & Torhymne (`anthems/<fm_id>/{hymne,tor}.m4a`, EBU-R128-normalisiert, 96k AAC-LC Stereo) plus **26 normalisierte Stadion-SFX** (`default/*.m4a`: Anpfiff-/Abpfiff-Pfiffe, Foul-/Elfmeter-Pfiffe, Buh-Rufe, Jubel, Stadion-Grundrauschen, Regen, Tackles/Stürze) – **388 Dateien** (**467,51 MiB** ZIP; Bau via `python scripts/build_club_audio_dlcs.py`).
  * **`Stadion-Fangesänge` (`club-chants`):** **2.450 Fangesänge für 154 Klubs** (`chants/<fm_id>/<nn>.m4a`, EBU-R128-normalisiert, 64k AAC-LC Mono) plus alle **26 `default/*.m4a`-SFX** – **2.476 Dateien** (**714,10 MiB** ZIP; Bau via `python scripts/build_club_audio_dlcs.py`).
  * **Web-Audio-3-Kanal-Live-Mixer (`frontend/src/lib/matchAudio.ts`):** Pre-Match-Button **„Vereinshymne“** vor Anpfiff (mit sanftem 0,8-s-Fade-out beim `Anpfiff`), Anpfiff-Pfiff, nahtloses Stadion-Grundrauschen (Kanal 1), zufälliger Fangesänge-Scheduler (~75 % Heim, ~25 % Gast leiser, Kanal 2), Ereignis-SFX & Torhymne mit Auto-Ducking und Überlappungsschutz (Kanal 3), Schlusspfiff beim `Abpfiff` sowie kompakte Mute-/Lautstärke-Steuerung im Live-Popup und in den Einstellungen (persistent in `localStorage`). Ohne Audio-DLC entstehen 0 Fehler, 0 404s und kein Audio-UI-Ballast.
  * **Transport, Persistenz & Download:** Auf **Tauri-Desktop** lädt `dlc_download_latest` (mit Fortschrittsanzeige via `dlc-download-progress`) die aktuellen Release-ZIPs direkt im Rust-Backend von GitHub herunter oder entpackt lokale Archive via `dlc_import_zip` / `dlc_import_local_dir` verlustfrei nach `<app_data_dir>/dlc/<pack_id>/` und liefert sie über `dlc://` (`http://dlc.localhost/...` unter Windows WebView2) mit striktem Path-Traversal-Schutz sowie HTTP-`Accept-Ranges`/`206 Partial Content` für `.m4a`/`.mp3` aus; im **Browser / auf dem iPad (PWA)** führt der 2-Schritte-Workflow (Safari-Download + direkter ZIP-Import) dieselben `.zip`-Dateien in die eigene IndexedDB `fussball_saison_dlc` ein (`loadDlcAudioBuffer` liest direkt via `Blob.arrayBuffer()` ohne Blob-URL-Leak). Da DLCs strikt getrennt vom Programmordner gespeichert werden (`<app_data_dir>/dlc/` bzw. IndexedDB `fussball_saison_dlc`), **bleiben sie bei App- und PWA-Updates vollständig erhalten** und müssen nicht neu importiert werden.
* **In-App-Einstellungen für Updates, Audio & DLCs (v0.5.0):** Über den Header-Button **`Einstellungen`** (auf Desktop & iPad/Mobile jederzeit erreichbar) zeigt `SettingsModal.svelte` installierte App-Version, Build-ID und Plattform (`Windows Desktop (Tauri)` vs. `iPad / Web-PWA`), prüft live gegen die GitHub Releases API (sowie `./version.json` & Service Worker auf der PWA), steuert Master-Lautstärke & Test-Pfiff des 3-Kanal-Stadion-Audio-Mixers und bietet plattformspezifische Ein-Klick-Aktionen:
  * **Windows Desktop (Tauri):** Direkter Download des kompakten **Windows Update-ZIP** (`fussball-saison-v0.5.0-windows-update.zip` ohne DLC-Neukopie) oder des vollständigen Installers sowie direkter Rust-Backend-Download & Update aller 4 Grafik- & Audio-DLCs (`player-faces`, `club-kits`, `club-anthems`, `club-chants`) mit Fortschrittsbalken.
  * **iPad / Web-PWA:** Button **„App aktualisieren“** / **„Cache erneuern & neu laden“** (aktiviert wartenden Service Worker via `SKIP_WAITING` und leert ausschließlich `saison-pwa-*`-Caches – Spielstände, Sammelkarten und DLCs in IndexedDB bleiben garantiert unangetastet) sowie ehrlicher 2-Schritte-DLC-Download & -Import.

### Grafik- & DLC-Größenübersicht (alle 6 Kategorien)

| Kategorie | Ziel | Abdeckung | Dateien | PNG-Größe | ZIP-Größe (`ZIP_STORED`) |
|---|---|---:|---:|---:|---:|
| Vereinslogos (`clubs`) | Basis-App (`public/logos/`) | 363 / 363 (100 %) | 363 | 33,60 MiB | – (im Repo/Build) |
| Wettbewerbslogos (`competitions`) | Basis-App (`public/logos/`) | 26 / 26 (100 %) | 26 | 1,80 MiB | – (im Repo/Build) |
| Nationalverbände (`nations`) | Basis-App (`public/logos/`) | 82 / 83 (98,8 %) | 82 | 7,68 MiB | – (im Repo/Build) |
| Pokale & Meisterschalen (`trophies`) | Basis-App (`public/logos/`) | 28 / 28 (100 %) | 28 | 2,42 MiB | – (im Repo/Build) |
| **Summe Basis-App** | **Lokal in Tauri & PWA** | **499 Assets** | **499** | **45,49 MiB** | **–** |
| Spielerbilder (`player-faces`) | Optionales DLC (`dlc-builds/`) | 9.407 / 10.480 (89,76 %) | 9.305 | 272,99 MiB | 274,03 MiB |
| Heim- & Auswärtstrikots (`club-kits`) | Optionales DLC (`dlc-builds/`) | 127 / 363 Klubs (34,99 %) | 254 | 136,88 MiB | 136,90 MiB |
| Stadion-Hymnen & SFX (`club-anthems`) | Optionales Audio-DLC (`dlc-builds/`) | 181 Klubs + 26 SFX | 388 | – (M4A) | 467,51 MiB |
| Stadion-Fangesänge (`club-chants`) | Optionales Audio-DLC (`dlc-builds/`) | 154 Klubs (2.450 Clips) + 26 SFX | 2.476 | – (M4A) | 714,10 MiB |
| **Summe Optionale DLCs** | **GitHub-Release-Assets** | **4 Pakete** | **12.423** | **–** | **1.592,54 MiB** |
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
  src/finances.rs   Klub-Finanzmodell (Spieltags-Einnahmen, laufende Kosten, Pokal/CL/EL & TV-/Titelprämien)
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

**Windows-Release-Installer, Update-ZIP & 7 GitHub-Release-Assets:** `node frontend/node_modules/@tauri-apps/cli/tauri.js build` erzeugt neben der optimierten Einzel-Binary (`target/release/fussball-saison.exe`) einen deutschsprachigen **NSIS-Installer** (`target/release/bundle/nsis/Fussball Saison_0.5.0_x64-setup.exe`, als Release-Asset `fussball-saison_0.5.0_x64-setup.exe`, `installMode: "currentUser"` – Installation **ohne Admin-Rechte**) sowie ein **MSI-Paket** (`target/release/bundle/msi/Fussball Saison_0.5.0_x64_en-US.msi`, als Release-Asset `fussball-saison_0.5.0_x64_en-US.msi`). Für schnelle Updates bestehender Installationen ohne DLC-Neukopie erzeugt `python scripts/build_windows_update_zip.py` das kompakte **Windows Update-Release** (`dlc-builds/fussball-saison-v0.5.0-windows-update.zip` mit `fussball-saison.exe`, `update-windows.ps1` und `UPDATE-ANLEITUNG.txt`), das ausschließlich die Programmdatei mit automatischem `.bak`-Backup ersetzt und `%APPDATA%` (Spielstände, Sammelkarten & DLCs) komplett unangetastet lässt. Zusammen mit den 4 optionalen DLC-ZIPs (`fussball-saison-player-faces-dlc.zip`, `fussball-saison-club-kits-dlc.zip`, `fussball-saison-club-anthems-dlc.zip`, `fussball-saison-club-chants-dlc.zip`) umfasst jedes GitHub-Release **7 Assets**.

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

* **Verifizierte Ligen & Spielpläne (2026/27):** Alle 20 Ligen (BL 34, 2. BL 34, PL 38, Championship 46, LaLiga 38, LaLiga 2 42, Serie A 38, Serie B 38, Ligue 1 34, Eredivisie 34, Danish Superliga 22, Eliteserien 30, Primeira Liga 34, Süper Lig 34, Jupiler Pro League 34, Chance Liga 30, Super League 1 26, Admiral Bundesliga 22, Scottish Premiership 22, Ekstraklasa 34 Spieltage) sowie 6 Pokale/Europapokale (UEFA Champions League, UEFA Europa League, DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia; 11 externe CL-/EL-Klubs) liegen unter `crates/sim-core/data/{leagues,schedules,squads,competitions}/` (per `build.rs` eingebettet).
* **Kader (10.480 Spieler über 363 Klubs):** 20 Ligen (352 Klubs) + `15_europa.json` (11 CL-/EL-Externe, strikt dedupliziert). Alter relativ zum Stichtag `01.08.2026`. Spieler tragen **EA-SPORTS-FC-27-Gesamtstärken & positions-spezifische Detailattribute** (`PlayerAttributes`), ergänzt um kalibrierte Werte für nicht in EA FC 27 lizenzierte Vereine; Spieler mit Künstlername (`common_name`) sind mit `first_name = ""`, `last_name = common_name` abgelegt. Vereine mit nur 1 realem Torwart oder sehr kleinem API-Kader werden beim Laden automatisch auf ≥ 2 Torhüter, alle Feldspieler-Linien und ≥ 18 Spieler aufgefüllt.
* **Neue Liga hinzufügen:** Eine neue JSON-Datei `crates/sim-core/data/leagues/NN_name.json` (plus optional `data/schedules/<liga-id>.json` und `data/squads/NN_name.json`) genügt – `build.rs` bettet sie automatisch ein. Details und Formatbeispiele siehe [DEVELOPMENT.md](DEVELOPMENT.md#42-neue-liga-hinzufügen-reine-daten-kein-code).
* **39 Achievements & Sammelkarten befüllen:** Alle 39 Slots liegen zentral in `crates/sim-core/data/achievements/catalog.json` (derzeit `condition: { "type": "unconfigured" }`, damit im Spielbetrieb noch nichts versehentlich auslöst). Zum Aktivieren genügt es, pro Slot `title`, `description`, optional `hint`, `condition` (z. B. `matches_simulated`, `goals_in_single_match`, `transfers_completed`, `single_transfer_fee_at_least`, `seasons_completed`, `tournament_completed` oder `custom_flag`) sowie die Kartenmetadaten auszufüllen und die zugehörigen Karten-Artworks unter `frontend/public/cards/card_01.png` … `card_39.png` abzulegen (`card.artwork_path`: `"cards/card_01.png"`). Details siehe [DEVELOPMENT.md](DEVELOPMENT.md).

## Offene Punkte

* **Taktik:** Individuelle Spielanweisungen / Pressing-Regler und In-Game-Wechselvorschläge fehlen noch (optionale Startaufstellung & Formationen `4-3-3`, `4-4-2`, `4-2-3-1` sowie Relegation & Aufstiegs-Playoffs sind integriert).
* **Pokale:** Einzelspiele statt Hin-/Rückspiel, keine Qualifikationsrunden/Amateurklubs, zufällige Auslosung statt realer Paarungen; Pokal-Torschützen sind im Statistik-Center filterbar, aber noch nicht als eigener Dashboard-Tab.
* **Transfers & Tabelle:** Keine Transferfenster, keine KI-Transfers; Tabellen-Tiebreaker sind Punkte, Tordifferenz, Tore (kein direkter Vergleich).
* **Daten & Qualität:** Vereins-/Spielerstärken und Marktwerte sind deterministisch geschätzt; keine Frontend-Unit-Tests.
