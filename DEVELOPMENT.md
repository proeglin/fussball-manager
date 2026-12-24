# Entwickler-Dokumentation – Fussball Saison (v0.8.15)

Diese Datei richtet sich gleichermaßen an Menschen und KI-Agenten. Die [README](README.md) ist die kurze
Einstiegs-/Nutzersicht; hier steht alles, was man zum Weiterentwickeln braucht. Alle Befehle wurden am
18.12.2026 auf Windows 11 (PowerShell) mit Rust 1.100, Node 26.13, npm 12.2 ausgeführt (Ausnahmen sind markiert).

Inhalt: [1 Überblick](#1-projektüberblick) · [2 Repo-Struktur](#2-repo-struktur) · [3 Setup](#3-setup-von-null) ·
[4 Workflows](#4-entwicklungs-workflows) · [5 Datenmodell](#5-datenmodell-referenz) ·
[6 Für KI-Agenten](#6-für-ki-agenten-harte-fakten) · [7 Roadmap](#7-offene-punkte--roadmap) ·
[8 UI & Design-System](#8-ui-design-system-nvidia--skeleton-5--tailwind-4)

---

## 1. Projektüberblick

**Was die App tut.** Interaktive Fußball-Saison-Simulation (kein klassischer Manager):

* **Saison interaktiv spielen:** Pro Spieltag wählt man einzelne Spiele aus und gibt das Ergebnis über einen
  **Live-Ticker** ein (Tor mit Minute/Schütze/Vorlage, gelbe/rote Karte, Wechsel, Verletzung, verschossener
  Elfmeter). Der Spielstand folgt ausschließlich aus den Tor-Ereignissen.
* **Live-Konferenz-Simulation & Spielbericht:** Alle nicht ausgewählten Spiele werden stärkebasiert anhand verfügbarer
  Startelf-Ratings (11 deutsche Taktik-Positionen `TW`–`RF`), Heimvorteil, Tagesform, Torchancen, Zweikämpfen,
  Disziplin und Verletzungen automatisch simuliert und im zentralen **Live-Konferenz-Popup** (`MatchdayLiveModal`)
  in Echtzeit animiert (Minutenzähler oben links, standardmäßig 30 s pro Halbzeit via `settings.ts` / `fussball_sim_settings`,
  Halbzeitpause mit spoilerfreier 1.-HZ-Ereignisansicht, 2. Halbzeit auf Knopfdruck, Gesamtübersicht bei Abpfiff,
  danach Wechsel ins Liga-Dashboard). Jede gespielte Partie lässt sich zudem im **Spielbericht-Modal**
  (`MatchReportModal`) mit Zeitleiste, Chancen, Zweikämpfen, Karten und Ausfällen inspizieren.
* **Sperren & Verletzungen:** Glatte Rote (2–3 Spiele), Gelb-Rot (1 Spiel), 5./10./15. Liga-Gelbe (1 Spiel) und
  Verletzungen (Simulation & Live-Ticker) schließen Spieler automatisch aus der Startelf aus und bauen sich pro
  Vereinsspiel wieder ab.
* **Dashboard & Statistik-Center:** Tabellen, Ergebnisse (bündiges Scoreboard-Grid, bereinigte `Bericht`-Buttons und Spieltags-/Runden-Wechsler `< X. Spieltag >` über `last_results {id, matchday?}`), Torschützen, Pokal-/CL-Ansichten, klickbare Vereine
  (**Kader-Modal**, gruppiert nach Torwart/Verteidigung/Mittelfeld/Sturm) sowie ein eigenes **Statistik-Center**
  (KPIs, Top-Scorer, Vorlagen, Zweikämpfe, Fairplay, Team-Statistiken und Saison-Chronik; ohne Positions-Aufschlüsselung).
* **Transfermarkt & Vertragslaufzeiten:** Spieler zwischen allen 363 Vereinen (auch ligaübergreifend und mit den 11 CL-/EL-Externen)
  transferieren – mit geführter **Käufer-Vereinsauswahl** beim Betreten des Reiters (im Header ausgegraut fixiert, Rücksetzung beim Verlassen),
  **Backend-Mehrspalten-Sortierung** über den gesamten gefilterten Pool (`sort_by`: `market_value`/`age`/`position`/`strength`/`contract_until`/`club`/`transfer_fee`/`name`, `sort_dir`: `asc`/`desc`),
  Positions-/Positionsgruppen-Filter, Filter „Nur auslaufende Verträge“, aufklappbarer Detailansicht mit Cartoon-Portrait und beiden Attribut-Spalten samt Balken, kalibrierten Marktwerten (`100 Tsd.–180 Mio. €`),
  Vertragslaufzeiten (`contract_until`), restlaufzeitabhängiger Ablöse (`0 €` ablösefrei / ~`55 %` auslaufend / `100 %` / ~`115 %` ≥ 4 J.) und spielstandgebundener Persistenz (strikt getrennt von `CustomDatabase`).
* **Klub-Finanzmodell (`crates/sim-core/src/finances.rs`):** Startbudgets bleiben unverändert bei `default_budget(club.strength)`. Jedes gewertete Spiel (Simulation & Live-Ticker, doppelbuchungsgeschützt über `Match::finance_settled`) verbucht laufende Spieltagskosten (`1,15 %` der wirtschaftlichen Basis aus `65 % default_budget(strength) + 35 % * 0,25 * Kader-Marktwert`), Heimspiel-Einnahmen (`42 %` der Spieltagskosten × Prestige-Faktor) und Ergebnis-Prämien (Sieg `1,56×` × Wettbewerbsfaktor, Remis `35 %`, Niederlage `0 €`; `CL 1,55 > EL 1,25 > Pokal 1,10 > Top-5 1,00 > sonstige 1. Liga 0,93 > 2. Liga 0,86`; bei K.o.-Siegen inkl. Elfmeterschießen zählt `winner`). Am Saisonende schüttet `compute_season_payouts` gestaffelte TV-/Tabellenplatz-Prämien (`2–10 %` des Referenzbudgets) sowie Meister-, Aufstiegs- und Pokal-/Europapokal-Finalprämien aus und setzt `Club::season_finance` (`#[serde(default)]`, 100 % v0.4.0-save-kompatibel) sauber zurück. `SquadModal` zeigt die kompakte Saison-Finanz-Leiste (operativer Saldo, Einnahmen, Kosten, Transfers, TV-Prämie), `SeasonEndModal` die TV-/Meisterprämie je Liga.
* **Saisonwechsel & Auf-/Abstieg:** Am Saisonende fasst `SeasonEndModal` Meister, Pokalsieger und Auf-/Absteiger
  zusammen und startet nahtlos die nächste Saison (Auf-/Abstieg, Prämien, Alterung/Entwicklung/Nachwuchs,
  Berger-Spielpläne für alle 20 Ligen, dynamische CL- & Europa-League-Qualifikation, Chronik).
* **Dynamische Spielerwert-Entwicklung (`crates/sim-core/src/development.rs`):** Aktualisiert im laufenden
  Spielstand exakt 2× pro Saison — einmal deterministisch zum Jahreswechsel/Winterpause in `finish_matchday`
  (`winter_update_done`, via `winter_trigger_step`) und einmal beim Saisonabschluss in `advance_to_next_season`
  (vor dem Stats-Reset, integriert mit +1 Alterung ohne Doppel-Update) — die positionsbezogenen
  EA-FC-27-Detailattribute, `overall` (Winter `−2..+3`, Saisonabschluss `−4..+4`, OVR/Attribute geclampt) und
  Marktwerte (`data::market_value_for_club`). Neue Felder (`Player::last_development`, `GameState::winter_update_done`,
  `development_report_seq`, `last_development_report`) tragen `#[serde(default)]` für 100 % Abwärtskompatibilität.
  API-Befehl: `development_report`; UI: Banner in `App.svelte`, `DevelopmentReportModal.svelte` (auch aus
  `Stats.svelte` & `SeasonEndModal.svelte`) sowie Delta-Badges in `SquadModal.svelte` & `PlayerAttributesPanel.svelte`.
* **Persistenz & Datenbank-Editor:** Automatisches Speichern (Auto-Save), benannte Slots und portabler
  `.json`-Export/-Import (Tauri-Dateisystem atomar bzw. Browser-IndexedDB) sowie ein dauerhafter
  **Datenbank-Editor** (`EditorModal`) für alle 363 Klubs.
* **Historische Turniere (WM & EM ab 1998, OpenFootball + echte Nationalteam-Kader):** Komplett vom Liga-`GameState` isolierter Spielmodus
  (`crates/sim-core/src/tournaments.rs`, Daten in `crates/sim-core/data/tournaments/historical.json` aus
  `openfootball/world-cup` & `openfootball/euro` sowie kompakte, deduplizierte Nationalteam-Kader in
  `crates/sim-core/data/tournaments/squads.json` [574,8 KB] und Porträt-URL-Mapping in
  `frontend/src/lib/tournamentPlayerImages.json`, reproduzierbar erzeugbar via `scripts/build_tournament_squads.py`).
  Umfasst alle **15 Turniere** (**8 Weltmeisterschaften** `1998`–`2026` inkl. 48-Team-WM 2026 und **7 Europameisterschaften**
  `2000`–`2024`) mit **408/408 echten Nationalteam-Kadern** (9.716 Spieler-Einträge, 6.097 einzigartige Spieler;
  Bild-Abdeckung 86,6 % über Einträge bzw. 81,4 % / 4.962 einzigartige Spieler aus 874 TheSportsDB-Cartoons & 4.088
  Wikimedia-Commons-Porträts; Quellen: Wikipedia MediaWiki API für WM 1998–2022 & EM 2000–2024, `players_fc27.csv` +
  Wikipedia-Nationalteams für WM 2026). Eigene API (`tournament_list`, `tournament_start`, `tournament_state`,
  `tournament_set_result`, `tournament_simulate_match`, `tournament_simulate_round`, `tournament_team_squad`,
  `tournament_export_json`, `tournament_import_json`), eigener Screen (`HistoricalTournaments.svelte`) inkl.
  `TournamentSquadModal.svelte`, Spielberichten mit echten Torschützen/Vorlagen/Karten & Torschützenliste sowie strikt
  getrennter Auto-Save-Persistenz (`saves/tournament-autosave.json` in Tauri bzw. IndexedDB `tournament_autosave` im Browser/PWA).
* **Wettbewerbe & Datenbasis:** 20 Ligen (Bundesliga, 2. Bundesliga, Premier League, Championship, LaLiga, LaLiga 2,
  Serie A, Serie B, Ligue 1, Eredivisie, Danish Superliga, Eliteserien [Herren-Top-Liga Norwegen statt Frauen-Toppserien],
  Primeira Liga, Süper Lig, **Jupiler Pro League**, **Chance Liga**, **Super League 1**, **Admiral Bundesliga**,
  **Scottish Premiership**, **Ekstraklasa**) + 6 Pokalwettbewerbe (UEFA Champions League, UEFA Europa League, DFB-Pokal, FA Cup,
  Copa del Rey, Coppa Italia) + **11 CL-/EL-Externe** (strikte Deduplizierung über `15_europa.json`, 0 Duplikate).
  Startsaison **2026/27** mit realen Vereinen (**363 Klubs**, **10.480 Spieler**), Spielplänen, Kadern und HD-Logos.
* **Plattformen, QA & Barrierefreiheit (v0.2.4):** Windows-Desktop-App (Tauri 2) und offlinefähige Browser-/iPad-PWA (WASM + Service Worker)
  im einheitlichen NVIDIA Dark-First Designsystem ([DESIGN.md](DESIGN.md)). In **v0.2.4** wurden sämtliche Befunde aus
  dem 4-Persona-QA-Lauf (`web-agent-testers`) behoben: Scroll-Reset & Fokus-Management bei View-/Tab-Wechseln,
  Focus-Trap + Fokus-Rückkehr im Sammelkarten-Detailmodal (`AchievementsModal`), verstecktes File-Input (`hidden`/`tabindex="-1"`)
  im `SaveModal`, `scroll-margin-bottom` + Footer-Abstand im `Setup`, kontrastreicher `#76b900`-Fokusrahmen für `<select>`/`nv-field`,
  Transfermarkt-2-Schritt-Kaufbestätigung + festes Feedback-Banner + debounced Live-Suche + rechtsbündiger `Aktion`-Header,
  Kontrast-/Touch-Target-Korrekturen (`Budget zu gering` > 7:1, Sortierbuttons `≥ 36×36 px`, Checkboxen `24×24 px`,
  Turnier-Buttons `≥ 36 px`), Editor-Validierungs-Auto-Scroll, `prefers-reduced-motion` + „2. Halbzeit überspringen (Abpfiff)“
  in `MatchdayLiveModal`, einheitliche deutsche Komma-Zahlen (`format.ts` via `Intl.NumberFormat("de-DE")`) & Singular/Plural-Grammatik,
  lokal gebündelte Wettbewerbslogos (`frontend/public/logos/competitions/*.png` inkl. Bundesliga & 2. Bundesliga auf dunklem Rahmen)
  sowie pragmatische Smartphone-Fixes (`< 640 px`: statischer Header mit horizontal scrollbaren Tabs, Spieltag ohne Ganzseiten-Overflow,
  sticky Viewport-begrenzte `PlayerAttributesPanel`-Karten in Tabellen).
* **PWA-Cache-Versionierung & Dashboard-Resilienz (v0.2.5):** Behebt `Unbekannter Befehl 'played_rounds'` nach PWA-Deployments über eine automatisch im Vite-Build gestempelte Cache-ID (`frontend/scripts/sw-build.mjs` → `saison-pwa-0.2.5-<wasmSha8>-<stamp>` in `dist/sw.js`), striktes Network-First für Navigation & `/wasm/*`, WASM-Cache-Busting (`?v=<BUILD_ID>`) + einmalige `sessionStorage`-geschützte Selbstheilung in `transport.ts` sowie `Promise.allSettled` in `Dashboard.svelte`.
* **FM27-HD-Logos M1 & M2 (363 Klubs, 26 Wettbewerbe, 82/83 Nationalverbände, 28/28 Trophies):** Wiederverwendbarer Nur-Lese-FMF/Zstd-Extractor (`scripts/fm27_db_extract.py`, Python stdlib + `compression.zstd`) für `lang_db.dat` (Nations, Competitions, Clubs inkl. Gender-Flag `0=Men`/`1=Women` und Nation-Index) sowie `people_db.dat` + `client_db.dat` (`name_table_extra_{0,1,2}.dat`) für alle ~701.095 Personen (685.354 extrahierte Personen mit UID, Namen, DOB & Nation). `scripts/sync_fm27_logos.py` (M1) matcht 363/363 Herren-Klubs und 26/26 Herren-Wettbewerbe (inkl. spanischer/italienischer Pseudonyme) nach `frontend/public/logos/clubs/` (33,60 MiB) und `frontend/public/logos/competitions/` (1,80 MiB). `scripts/sync_fm27_nations_trophies.py` (M2) ergänzt `scripts/fm27_id_map.json`, `frontend/src/lib/nationLogos.json` sowie `frontend/src/lib/trophyLogos.json` und kopiert 1:1 ohne Neukompression **82/83 Nationalverbandslogos** (7,68 MiB, alle 15 WM-/EM-Turniere + 16 Liga-Länder; nur historisches `SCG`/Serbien & Montenegro nutzt den FIFA-Code-Fallback) nach `frontend/public/logos/nations/` sowie **28/28 Pokale & Meisterschalen** (2,42 MiB, alle 26 Saison-Wettbewerbe + FIFA WM `1301385` & UEFA EM `1301388`) nach `frontend/public/logos/trophies/`. UI-Komponenten: `Logo.svelte`, `CompLogo.svelte`, `NationLogo.svelte` (Historische Turniere & `TournamentSquadModal`) und `TrophyLogo.svelte` (`SeasonEndModal`, `Stats`-Chronik, `Dashboard`, `HistoricalTournaments`); `sw.js` cached alle `./logos/*`-Unterordner per Stale-While-Revalidate in `saison-logos-v2`.
* **FM27-HD-Spielerbilder (M3), FM27-HD-Trikots (M4) & Stadion-Audio-DLCs (`club-anthems`, `club-chants`):**
  * **`player-faces` (M3):** `scripts/build_fm27_player_dlc.py` matcht alle 10.480 Kader-Spieler dreistufig hochpräzise (9.407 / 10.480 = **89,76 %**) gegen `FM27Database.load_people()` + `K:\Football_Data\Player\` und erzeugt das kompakte Repo-Mapping `frontend/src/lib/playerFmIds.json` (~538 KiB, `byApiId` + `byNameDob`) sowie das gitignorierte `ZIP_STORED`-Archiv `dlc-builds/fussball-saison-player-faces-dlc.zip` (9.305 einzigartige PNGs, **272,99 MiB** PNG / **274,03 MiB** ZIP).
  * **`club-kits` (M4):** `scripts/build_fm27_kits_dlc.py` matcht alle 363 verifizierten Klubs aus `scripts/fm27_id_map.json` gegen `K:\Football_Data\Kits\` (`<FM_CLUB_ID>_home.png` & `<FM_CLUB_ID>_away.png`; **127 / 363 Klubs = 34,99 %**, 127 Heim + 127 Auswärts = 254 Original-PNGs) und erzeugt `frontend/src/lib/clubKits.json` (~28 KiB) sowie das gitignorierte `ZIP_STORED`-Archiv `dlc-builds/fussball-saison-club-kits-dlc.zip` (**136,88 MiB** PNG / **136,90 MiB** ZIP).
  * **`club-anthems` & `club-chants` (Stadion-Audio):** `scripts/build_club_audio_dlcs.py` normalisiert `K:\Football_Data\Sounds` (nur lesend!) parallel per `ffmpeg` (EBU R128 `loudnorm=I=-16:TP=-1.5:LRA=11`, `44100 Hz`, `-movflags +faststart`; kurze Clips `< 3 s` wie Schiri-Pfiffe per `volumedetect` + `volume` + `alimiter`, mit lokalem Cache in `dlc-builds/.audio-cache/`), matcht **181 / 363 Klubs** (0 Fehlmatches) und erzeugt `frontend/src/lib/clubAudio.json` (~102 KiB) sowie `dlc-builds/fussball-saison-club-anthems-dlc.zip` (388 Dateien, **467,51 MiB**: 181× `hymne.m4a` + 181× `tor.m4a` + 26× `default/*.m4a`) und `dlc-builds/fussball-saison-club-chants-dlc.zip` (2.476 Dateien, **714,10 MiB**: 2.450 Fangesänge für 154 Klubs + 26× `default/*.m4a`).
  * **Tauri-Backend (`src-tauri/src/dlc.rs`):** Speichert alle 4 Pakete atomar unter `<app_data_dir>/dlc/<pack_id>/` (`FUSSBALL_SAISON_DLC_DIR` für isolierte Tests), registriert `dlc://` (`http://dlc.localhost/<pack_id>/<rel_path>` unter Windows WebView2) mit striktem Path-Traversal-Schutz (`[a-z0-9_-]` + `.png`/`.m4a`/`.mp3`) sowie **`Accept-Ranges: bytes` & `Range` → `206 Partial Content` / `416`** und bietet `dlc_status`, `dlc_import_zip`, `dlc_download_latest`, `dlc_import_local_dir`, `dlc_remove`, `dlc_pick_zip_file`, `dlc_pick_folder` und `open_external_url`.
  * **Web-Audio-Live-Mixer (`frontend/src/lib/matchAudio.ts`) & PWA-IndexedDB (`dlcStorage.ts`, `dlc.ts`):** 3-Kanal-Web-Audio-Graph (Kanal 1 Stadion-Grundbett mit Crossfade-Loop, Kanal 2 Fangesänge-Scheduler ~75 % Heim / ~25 % Gast, Kanal 3 Effekte & Hymnen mit Auto-Ducking auf Kanal 1 & 2, Überlappungsschutz und Master-`GainNode` persistent in `settings.ts`). `loadDlcAudioBuffer` lädt unter Tauri via `fetch('http://dlc.localhost/...')` und unter Browser/iPad-PWA direkt via `Blob.arrayBuffer()` aus IndexedDB `fussball_saison_dlc` ohne Blob-URL-Leak. Pre-Match-Hymne in `Matchday.svelte`, Live-Audio-Bar in `ManualMatchModal.svelte`, Audio-Einstellungen & Test-Pfiff in `SettingsModal.svelte`.
  * **UI, Einstellungen & Windows Update-Release (`SettingsModal.svelte`, `DlcSection.svelte`, `DlcModal.svelte`, `scripts/build_windows_update_zip.py`):** Header-Button **`Einstellungen`** öffnet das zentrale Update-, Audio- & DLC-Modal für Desktop & iPad/Mobile (zusätzlich bleibt `Grafik-DLC` im Hauptmenü erhalten). `PlayerAvatar.svelte` fällt ohne DLC nahtlos auf Cartoons/Initialen zurück; `ClubKit.svelte` zeigt Heim-/Auswärtstrikots im `SquadModal`-Header sowie im `MatchReportModal`-Scoreboard und blendet ohne installiertes Paket oder fehlendes Trikot rückstandsfrei aus (0 Fehler, 0 404s). `python scripts/build_windows_update_zip.py` baut `dlc-builds/fussball-saison-v<VERSION>-windows-update.zip` (`fussball-saison.exe`, `update-windows.ps1`, `UPDATE-ANLEITUNG.txt`) für schnelle Windows-Updates ohne DLC-Neukopie. Da DLCs getrennt vom Programmordner unter `<app_data_dir>/dlc/` (Tauri) bzw. in der dedizierten IndexedDB `fussball_saison_dlc` (Browser/iPad-PWA) abgelegt werden, bleiben installierte Pakete bei App-Updates erhalten. **Größenbilanz:** Basis-App-Logos im Repo (`clubs` 33,60 MiB + `competitions` 1,80 MiB + `nations` 7,68 MiB + `trophies` 2,42 MiB = **45,49 MiB** / 499 PNGs) vs. 4 optionale DLCs (**1.592,54 MiB** ZIP über 12.423 Dateien: `player-faces` 274,03 MiB, `club-kits` 136,90 MiB, `club-anthems` 467,51 MiB, `club-chants` 714,10 MiB). Ein GitHub-Release umfasst damit **7 Assets** (NSIS-Setup, MSI-Installer, Windows Update-ZIP + 4 DLC-ZIPs).
* **Startbildschirm** mit Checkboxen für alle 26 Wettbewerbe; nur gewählte werden simuliert.
* **Achievements & Sammelkarten (39 aktive Karten & Trigger, spielstandübergreifend):** Zentrales System in
  `crates/sim-core/src/achievements.rs` + `crates/sim-core/data/achievements/catalog.json` (exakt 39 nummerierte
  Karten `ach_01`–`ach_39` / `01/39`–`39/39` mit Seltenheiten `common`/`rare`/`epic`/`legend` → `Gewöhnlich`/`Selten`/`Episch`/`Legendär`, `0` `unconfigured`).
  Alle 39 Freischalt-Trigger sind über Backend-Hooks in `sim-core::api` (`record_game_command_hook`,
  `record_tournament_command_hook`) sowie gezieltes Frontend-Tracking (`stats_tab_visited` in `Stats.svelte`)
  spielstandübergreifend verdrahtet (Saison `01–06`, manuelle Spiele `07–12`, Transfers `13–17`, Statistiken `18–22`,
  Historische Turniere `23–28` über alle 15 WM/EM-Turniere, Editor & Custom-DB-Saison `29–33`, Geheim-Trigger `34–38`
  inkl. 3-Tore-Comeback & 90.+-Siegtor sowie automatisch freischaltende Platin-Karte `39/39` via `all_other_unlocked`).
  Persistenz auf Profil-Ebene (abwärtskompatibel über `#[serde(default)]`): atomar unter
  `<app_data_dir>/profile/achievements.json` in Tauri (`FUSSBALL_SAISON_PROFILE_DIR` für Tests) bzw. im eigenen
  IndexedDB-Store `achievements` (DB-Version 4) im Browser/iPad-PWA. UI: Header-Button `Sammelkarten X/39` bleibt bei
  `unlocked_count === 0` unsichtbar und erscheint ab der 1. Karte. Alle neu freigeschalteten Karten erscheinen zunächst
  über das klickbare **Top-Right-Unlock-Popup** (`AchievementToast.svelte`, 12 s mit Hover-/Focus-Pause, Queue &
  separatem `×`-Dismiss); ein Klick auf eine Karte mit `reveal_video_path` (nicht `common`) übergibt deren `DOMRect` als `originRect` an
  `ImmersiveCardReveal.svelte` für eine flüssige FLIP-Expand-Animation (~460 ms) mit direktem Ton-Start in den
  **5-Phasen-Immersive-Reveal** (`footage` mit getimten Satz-Cue-Untertiteln via `buildSubtitleCues` → `hold` `1,2 s`
  Standbild am Freeze-Punkt `reveal_freeze_at_sec` → `zoom` `2,5 s` langsamer S-Kurven-Kamera-Zoom auf
  `reveal_zoom_origin` → `morph` `2,6 s` radialer Gold-Morph mit Energie-Saum & Foil-Kristallisation → `showcase`),
  während ein Klick auf **`Gewöhnlich`-Karten & Karten ohne Video** per FLIP-Expand (~430 ms) das dedizierte
  **3D-Karten-Popup** (`CardShowcaseModal.svelte` – Nebeneinander-Layout auf Desktop & iPad `768×1024`: links die
  interaktive 3D-Karte `TradingCard.svelte`, rechts direkt daneben der Beschreibungstext aus `card.flavor_text` &
  Freischalt-Bedingung, komplett ohne Video; konsistent auch beim Klick auf freigeschaltete Karten ohne Video in
  `AchievementsModal.svelte`) öffnet. Dazu kommt die wiederverwendbare **3D-Holografie-Sammelkarte** (`TradingCard.svelte`,
  2:3-Format, interaktiver 3D-Tilt & Refractor-/Bronze-Glanz, `prefers-reduced-motion`-konform).
  Aktiv eingebundene Karten (alle 16/16 `Gewöhnlich`-Karten + `04/39 Selten` = 17 fertige Artworks):
  `01/39 · Der totale Fußball` (`ach_01`), `02/39 · Das italienische 3‑5‑2` (`ach_02`), `03/39 · Schande von Gijón` (`ach_03`),
  `07/39 · Das Drama von Pasadena` (`ach_07`), `08/39 · Das Wunder von Bern` (`ach_08`), `09/39 · Tiki‑Taka` (`ach_09`),
  `13/39 · Der 4-Minuten-Meister` (`ach_13`), `14/39 · Gelbe und Rote Karten` (`ach_14`),
  `18/39 · Das erste Golden Goal` (`ach_18`), `19/39 · Hillsborough‑Katastrophe` (`ach_19`),
  `23/39 · Panenkas Lupfer` (`ach_23`), `24/39 · Eine Million Pfund` (`ach_24`), `25/39 · Wembley-Tor` (`ach_25`),
  `29/39 · Islands „Huh“-Sensation` (`ach_29`), `30/39 · 91 Tore in einem Kalenderjahr` (`ach_30`) und
  `34/39 · Cruyffs Dream Team` (`ach_34`) – jeweils als `848×1264` WebP-Artwork unter `frontend/public/cards/card_XX.webp`
  ohne Reveal-Video – sowie `04/39 · Die Hand Gottes` (`ach_04`, `Selten`, `frontend/public/cards/card_04.webp`,
  `frontend/public/cards/card_04_reveal.mp4` [H.264 Main@4.0 `1280×720` 30fps + AAC-LC 48 kHz `-16 LUFS`, `+faststart`],
  `reveal_freeze_at_sec: 10.2` / `reveal_zoom_origin: [0.498, 0.378]`).
  Alle 17 sind datengetrieben über `CARD_PREVIEW_ENTRIES` in `frontend/src/lib/cardAssets.ts` und die kompakte,
  scrollbare Vorschauliste (`max-h-[340px]`) in `SettingsModal.svelte` (**„Popup + Karte testen“** bzw.
  **„Popup + Reveal testen“** / **„Video direkt“**) sofort als reine Vorschau (0 Profil-Unlocks) abrufbar.
  `sw.js` streamt `./cards/*.mp4` (Range-Requests) direkt über das Netzwerk und cacht Karten-Artworks Network-First im
  eigenen `CARD_CACHE` (`saison-cards-v1`).
  **Weitere Artworks/Videos ergänzen (ohne Code-Umbau):**
  1. Fertige Karten-Artworks (`.webp`/`.png`) und optionale Reveal-Videos (`.mp4`) unter `frontend/public/cards/`
     ablegen und im Katalog `card.artwork_path` sowie optional `card.reveal_video_path`, `card.reveal_freeze_at_sec`
     und `card.reveal_zoom_origin` eintragen (Auflösung über
     `resolveCardAssetUrl` in `frontend/src/lib/cardAssets.ts`, vorbereitet für ein künftiges `cards-media`-DLC).
  2. Danach `cargo test --workspace` sowie `npm --prefix frontend run wasm` ausführen, damit der aktualisierte
     eingebettete Katalog auch im WASM-Build enthalten ist.

### Architektur

```
┌───────────────────────── Frontend: Svelte 5 + Vite 7 + TypeScript (frontend/) ────────────────────┐
│  App.svelte ── Setup | Dashboard | Matchday | Transfers | Stats | HistoricalTournaments           │
│  Modals: SquadModal · LineupModal · MatchReportModal · MatchdayLiveModal · SaveModal · SeasonEndModal · EditorModal │
│          │                                                                                        │
│          ▼   api.xyz()  (frontend/src/lib/api/index.ts – EINZIGE Schnittstelle zum Kern)          │
│  transport.ts: "__TAURI_INTERNALS__" in window ?                                                  │
└──────────┬──────────────────────────────────────────────────┬─────────────────────────────────────┘
      ja   │ invoke("sim_call", {cmd, args})             nein │ WASM: call(cmd, JSON-String)
           ▼                                                  ▼
┌──────────────────────────────┐                  ┌──────────────────────────┐
│ src-tauri (Tauri 2)          │                  │ crates/sim-wasm          │
│ Mutex<GameState/CustomDb>    │                  │ thread_local State/Db    │
│ `sim_call` + `storage.rs`    │                  │ wasm-bindgen `call`      │
└──────────────┬───────────────┘                  └────────────┬─────────────┘
               └───────────────┬───────────────────────────────┘
                               ▼
               ┌─────────────────────────────────────────────────┐
               │ crates/sim-core  (reine Rust-Lib)               │
               │ api::dispatch / dispatch_with_db(state, db, …)  │
               │   → state / sim / competition / season / stats  │
               │     transfer / table / editor / save / data     │
               │ data/*.json per build.rs eingebettet            │
               └─────────────────────────────────────────────────┘
```

**Datenfluss:** Eine UI-Aktion ruft `api.<fn>()` → `transport` schickt `(cmd, args)` an Tauri **oder** WASM →
beide landen in `sim_core::api::dispatch(state, cmd, args)` → Core mutiert den einen `GameState` und gibt JSON
zurück → Frontend rendert. Es gibt **keine** zweite Logik im Frontend: Tabellen, Kalender, Simulation und
Transferregeln leben ausschließlich in `sim-core`. Der Spielstand ist komplett serialisierbar
(`export_state`/`import_state`).

**Designregel:** `sim-core` hängt nur von `serde`, `serde_json` und `sha2` ab (keine Dateisystem-, Thread-, Zeit- oder
Tauri-Abhängigkeit), damit es nach WASM kompiliert. Das ist per `cargo check -p sim-wasm --target
wasm32-unknown-unknown` geprüft (siehe 4.1).

**Authentifizierung & Mehrbenutzer-Datentrennung:**
- Beim Start erscheint immer das blockierende `LoginModal.svelte` (kein automatisches stilles Einloggen). Beim allerersten Start wird automatisch der Standard-Testbenutzer `admin` mit Passwort `123` angelegt; eventuell vorhandene un-gescopte Legacy-Daten werden verlustfrei in den Bereich von `admin` migriert.
- Passwörter werden ausschließlich gesalzen via PBKDF2-HMAC-SHA256 (`sim-core::password`) gespeichert (`<app_data_dir>/users.json` in Tauri bzw. `localStorage` `fussball_saison_auth_users_v1` in der Web-/iPad-PWA über WASM-Exports `auth_hash_password`/`auth_verify_password`, sodass auch unsicheres HTTP-LAN-Testing ohne `crypto.subtle` funktioniert).
- Jeder Benutzer hat strikt getrennte Daten für Datenbank-Overrides, Achievements/Sammelkarten und Speicherstände (`<app_data_dir>/users/<slug>/{saves,custom-db,profile}` bzw. IndexedDB-Keys `user:<slug>:*`), während globale Grafik- & Audio-DLCs geteilt bleiben. Bei Login/Logout wird der komplette Backend-/WASM-Zustand atomar umgeladen bzw. zurückgesetzt (`auth_status`, `auth_login`, `auth_register`, `auth_change_password`, `auth_logout`).
- In `SettingsModal.svelte` („Konto & Passwort“) können angemeldete Benutzer ihr Passwort ändern oder sich zum Benutzerwechsel abmelden.

---

## 2. Repo-Struktur

```
jiaolong/                         Repo-Root (Cargo-Workspace + npm-Hilfsskripte)
├── Cargo.toml                    Workspace: sim-core, sim-wasm, src-tauri; Release-Profil opt-level "s" + LTO
├── package.json                  Root-Skripte: setup, tauri, dev:web, build:web, wasm
├── .github/workflows/deploy-pwa.yml  GitHub-Actions-Workflow für GitHub Pages (WASM + Vite-Build)
├── scripts/serve-pwa.ps1         Lokales Windows-Startskript für PC/iPad (LAN + optional -Tunnel)
├── README.md                     Kurzer Einstieg (User-Sicht + iPad-PWA-Anleitung)
├── DEVELOPMENT.md                diese Datei
├── DESIGN.md                     verbindliches NVIDIA Dark-First Design-System (Tokens, Layout, Komponenten)
├── crates/
│   ├── sim-core/                 DER Kern (Lib-Crate, kein Tauri/FS/Threads)
│   │   ├── build.rs              bettet data/{leagues,schedules,squads,competitions}/*.json ein
│   │   ├── data/
│   │   │   ├── leagues/NN_name.json        Liga-Definition: Vereine, Stärke, Budget, Kader-Template
│   │   │   ├── schedules/<liga-id>.json    echter Spielplan 2026/27 (Paarung, Spieltag, Datum)
│   │   │   ├── squads/NN_name.json         echte Kader (TheSportsDB); 15_europa.json = 26 CL-/EL-Externe
│   │   │   ├── competitions/<id>.json      Pokal/CL: Stufen, Teilnehmer, ggf. Ligaphase + externe Klubs
│   │   │   └── achievements/catalog.json   39 versteckte Achievement- & Sammelkarten-Slots (`ach_01`..`ach_39`)
│   │   ├── src/
│   │   │   ├── lib.rs            Modul-Exports, re-exportiert model::* und GameState
│   │   │   ├── achievements.rs   Spielstandübergreifendes Achievement- & Sammelkarten-System (`AchievementProfile`, Evaluierungs-Engine)
│   │   │   ├── model.rs          Datentypen (Player, Club, Match, Event, League, Competition, Round, Step, Selection)
│   │   │   ├── state.rs          GameState: Konstruktoren, Ticker-Eingabe, finish_matchday, Lookup-Helfer
│   │   │   ├── stats.rs          Statistik-Center: Lese-Aggregation (KPIs, Spieler- & Team-Statistiken)
│   │   │   ├── api.rs            dispatch(state, cmd, json) -> json; alle Befehle, View-Strukturen
│   │   │   ├── data.rs           JSON -> Modell, FNV-1a-Stärke/Marktwert, Kadergenerierung, Spielpläne
│   │   │   ├── editor.rs         Datenbank-Editor & Custom-Database-Overlay (`CustomDatabase`, Validierung, Live-Sync)
│   │   │   ├── competition.rs    Pokal-Aufbau, K.o.-Auslosung (advance), Kalender (build_calendar), Katalog
│   │   │   ├── sim.rs            Spielsimulation (Stärke, erwartete Tore, Poisson, Ereignisse)
│   │   │   ├── schedule.rs       Doppelrunde per Kreismethode (Fallback ohne Spielplan-Datei & Folgesaisons)
│   │   │   ├── season.rs         Saisonabschluss, Auf-/Abstieg, Spieler-Alterung/-Entwicklung/Nachwuchs, CL-Qualifikation & Saisonwechsel
│   │   │   ├── table.rs          Tabellenberechnung, Torschützen
│   │   │   ├── transfer.rs       Marktsuche, Transferregeln
│   │   │   ├── save.rs           versioniertes Save-Envelope-Format (`SaveFile`, `SaveMeta`, Validierung)
│   │   │   └── rng.rs            deterministischer Zufall (seedbar, ohne externe Crates)
│   │   └── tests/
│   │       ├── availability.rs   Sperren (Rot/Gelb-Rot/5. Liga-Gelbe), Verletzungen, Startelf-Ausschluss, Heilung, v1-Kompat
│   │       ├── competitions.rs   Auswahl, Kalender, K.o.-Runden, CL-Externe, Extern↔Liga-Transfer, API
│   │       ├── core.rs           Ligen, Spielpläne 2026/27, 11 Positionen, Datenintegrität, Ticker, Transfers, Determinismus
│   │       ├── editor.rs         Datenbank-Editor: 180-Klubs-Suche, Vollständigkeitsprüfung, Persistenz, Mindestkader-Schutz, Reset
│   │       ├── lineups.rs        Optionale Startaufstellungen & Formationen (4-3-3, 4-4-2, 4-2-3-1), Validierung, Sim-Nutzung, v1-Kompat
│   │       ├── save.rs           SaveFile-Roundtrip (Tabellen/Events/Transfers/Pokale), JSON-Größe, v1-Kompat, Negativ-Tests
│   │       ├── season_rollover.rs Saisonwechsel, Auf-/Abstieg, Transfers, Alterung/Nachwuchs, Berger-Spielplan, Mehr-Saisons & Save-Kompat
│   │       ├── simulation.rs     Monte-Carlo-Kalibrierung (Favorit vs. Underdog), Dünnkader-Fallback, Spieler-Saisonstats
│   │       ├── stats.rs          Statistik-Center: Empty State, Filter All/Liga/Pokal, Formeln & Zweikampfschwelle
│   │       └── transfers.rs      Transfermarkt-Sortierung (alle 8 Felder asc/desc über Gesamtpool), Guards, Save-Roundtrip & Custom-DB-Isolation
│   └── sim-wasm/src/lib.rs       wasm-bindgen: `call(cmd, args_json) -> json`; hält GameState + CustomDatabase
├── src-tauri/                    Tauri-2-Shell
│   ├── src/lib.rs                `sim_call` (inkl. Auto-Sync Custom-DB) + Save-Commands (`save_autosave`, `load_autosave`, Slots)
│   ├── src/storage.rs            atomare Datei-Persistenz in `<app_data_dir>/{saves,custom-db}/` (`.tmp` + `rename`) + 3 Unit-Tests
│   ├── src/main.rs               Einstieg
│   ├── tauri.conf.json           Fenster 1200x800; beforeDevCommand/-BuildCommand rufen npm --prefix frontend auf
│   ├── build.rs, icons/          Tauri-Build, App-Icons
│   └── gen/ (ignoriert)          generierte Capability-Schemas
└── frontend/                     Svelte 5 + Vite 7 + TS (Dev-Port 1420, strictPort)
    ├── package.json              Skripte: dev, build, build:web, build:pwa, preview, check (svelte-check), wasm (wasm-pack), tauri
    ├── index.html, vite.config.ts, svelte.config.js, tsconfig.json
    ├── public/                   manifest.webmanifest, sw.js (Service Worker), _headers, .nojekyll, icons/ (icon-192/512/maskable + apple-touch-icon); wasm/ (generiert, ignoriert)
    └── src/
        ├── main.ts, app.css      app.css: Tailwind 4 + Skeleton-Theme + Projekt-Utilities (siehe Abschnitt 8)
        ├── design-tokens.css     NVIDIA-Design-Tokens (`--color-nv-*`, `--font-nv-*`, `--radius-nv-*`) aus `DESIGN.md`
        ├── App.svelte            Shell: Tabs, Setup-Umschaltung, Overview-State, Modal-Anbindung
        ├── screens/
        │   ├── Setup.svelte      Startbildschirm: 13 Wettbewerbe als antippbares Card-Grid -> api.newGame
        │   ├── Dashboard.svelte  Tabelle/Ergebnisse/Torschützen bzw. Pokalrunden/CL-Ligaphase; klickbare Vereine & Spielberichte
        │   ├── Matchday.svelte   Spiel wählen (User-Icon) -> Pre-Match-Panel (Aufstellung/Ausfälle) -> Anpfiff -> ManualMatchModal (Abpfiff) -> Rest simulieren
        │   ├── Transfers.svelte  Marktsuche (Filter Liga/Position/Positionsgruppe/Name), Käufer wählen, Transferhistorie
        │   └── Stats.svelte      Statistik-Center: KPIs, Top-Scorer/Vorlagen/Zweikämpfe/Karten, Team-Statistiken & Saison-Chronik
        └── lib/
            ├── SquadModal.svelte       Kader-Popup (11 Positionen gruppiert in TW/ABW/MF/ST; Ausfall-Badges, Alter, Stärke, Marktwert)
            ├── LineupModal.svelte      Aufstellungs- & Taktik-Popup (4-3-3, 4-4-2, 4-2-3-1, Live-Ratings, 11 Slots mit Tausch-Dropdown)
            ├── ManualMatchModal.svelte Nicht wegklickbares Live-Simulations-Popup nach Anpfiff (Ereignisse, K.-o.-Elfmeterschießen, Abpfiff)
            ├── MatchReportModal.svelte Spielbericht-Popup (Ereignis-Zeitleiste, Torchancen, Zweikämpfe, Karten, Verletzungen, Startaufstellungen)
            ├── MatchdayLiveModal.svelte Live-Konferenz-Popup (Echtzeit-Minutenzähler oben links, 30 s/HZ, Halbzeitpause ohne 2.-HZ-Spoiler, Gesamtübersicht)
            ├── settings.ts             Einstellungen in `localStorage` (`fussball_sim_settings`, u. a. `simHalfDurationSeconds = 30`, geclamped `1..=120`)
            ├── EditorModal.svelte      Datenbank-Editor-Popup (Mannschaftssuche, Spieler hinzufügen/entfernen, Validierung, Reset)
            ├── SaveModal.svelte        Spielstand-Popup (Auto-Save-Status, benannte Slots, JSON-Export/-Import)
            ├── SeasonEndModal.svelte   Saisonabschluss-Popup (Meister, Pokalsieger, Auf-/Abstieg, Übergang in nächste Saison)
            ├── Logo.svelte, CompLogo.svelte, NationLogo.svelte, TrophyLogo.svelte  Lokale FM27-HD-Grafiken (288 Klubs, 20 Wettbewerbe, 82/83 Nationen, 22/22 Pokale/Meisterschalen) + JSON-Maps (`clubLogos.json`, `nationLogos.json`, `trophyLogos.json`, `logos.json`)
            ├── PlayerAvatar.svelte, playerCartoons.json, playerFmIds.json  FM27-HD-Spielerbilder-DLC-Lookup (7.999 / 8.418 = 95,02 %) + Player-Cartoon-Fallback (`strCartoon`-CDN-Map) + Offline-Initialen
            ├── DlcModal.svelte, ClubKit.svelte, clubKits.json, dlc.ts, dlcStorage.ts  Optionales Grafik-DLC-System (`player-faces` & `club-kits`, Tauri `dlc://` + Browser/iPad-PWA IndexedDB `fussball_saison_dlc`)
            ├── positions.ts            Metadaten, Gruppen, Farben & Sortierung für die 11 deutschen Taktik-Positionen
            ├── availability.ts         Formatierung & Badges für Sperren (`suspension`) und Verletzungen (`injury`)
            ├── storage.ts              einheitliche Persistenz (Saves + Custom-DB): Tauri-Commands (Desktop) vs. IndexedDB (Browser/PWA)
            ├── format.ts               Formatierer (z. B. eur())
            ├── competitionStyle.ts     Markenfarben & Fallback-Kürzel je Wettbewerbs-ID (Setup-Karten)
            └── api/
                ├── index.ts            `api.*` – typisierte Wrapper je Befehl
                ├── transport.ts        Tauri vs. WASM (Auto-Erkennung), `backendName`
                └── types.ts            TS-Typen, spiegeln die JSON-Antworten des Kerns
```

**Einbettung per `build.rs`:** `crates/sim-core/build.rs` liest je Unterordner von `data/` alle `*.json`,
sortiert nach Dateiname und schreibt nach `$OUT_DIR/embedded_leagues.rs` die Konstanten `EMBEDDED_LEAGUES`,
`EMBEDDED_SCHEDULES`, `EMBEDDED_SQUADS`, `EMBEDDED_COMPETITIONS` (`&[(&str Dateiname, &str Inhalt)]` via
`include_str!`). `cargo:rerun-if-changed` pro Ordner: neue/geänderte Datei → automatischer Rebuild. Die
Dateinamen-Reihenfolge ist die Anzeigereihenfolge (daher die `NN_`-Präfixe bei Ligen/Kadern).

---

## 3. Setup von Null

### Voraussetzungen

| Was | Version / Hinweis |
|---|---|
| Rust | stable (getestet 1.100) via [rustup](https://rustup.rs); Edition 2021 |
| Node.js | ≥ 20 (getestet 26.13); npm 12 |
| Windows-Tauri-Prereqs | Visual Studio Build Tools (Workload „Desktop development with C++“, MSVC + Windows SDK) und **WebView2** (auf Windows 11 vorinstalliert) – siehe <https://v2.tauri.app/start/prerequisites/> |
| Browser-Modus (optional) | `rustup target add wasm32-unknown-unknown` und `cargo install wasm-pack` |

Prüfen: `rustc -V; cargo -V; node -v; npm -v`. Eine Tauri-CLI muss **nicht** global installiert werden – sie liegt
als npm-Dev-Dependency in `frontend/`.

### Schritt für Schritt (vom Repo-Root)

```powershell
git clone <repo-url> fussball-manager; cd fussball-manager       # bzw. das Worktree-Verzeichnis (jiaolong)
cargo test --workspace                  # 1. Workspace bauen + testen (84 Tests; bettet die JSON-Daten ein)
npm run setup                           # 2. = npm --prefix frontend install
npm --prefix frontend run check         # 3. svelte-check: 0 Fehler (2 bekannte Warnungen)

# 4a. Desktop-App im Entwicklungsmodus (startet Vite auf :1420 + Fenster)
node frontend/node_modules/@tauri-apps/cli/tauri.js dev

# 4b. Debug-Build ohne Installer  ->  target\debug\fussball-saison.exe
node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --no-bundle

# 4c. Release-Build mit Windows-Installern (NSIS + MSI) & Windows Update-ZIP
#     -> target\release\fussball-saison.exe
#     -> target\release\bundle\nsis\Fussball Saison_0.8.15_x64-setup.exe (Deutsch, currentUser – ohne Admin-Rechte)
#     -> target\release\bundle\msi\Fussball Saison_0.8.15_x64_en-US.msi
#     -> dlc-builds\fussball-saison-v0.8.15-windows-update.zip (via python scripts/build_windows_update_zip.py)
node frontend/node_modules/@tauri-apps/cli/tauri.js build
python scripts/build_windows_update_zip.py

# 4d. Browser/PWA ohne Tauri (WASM-Release-Build + Vite-Bundle)
npm --prefix frontend run wasm          # wasm-pack --release -> frontend/public/wasm/ (~4,14 MB roh / ~817,6 KB gzip)
npm --prefix frontend run build:web     # Produktions-Build nach frontend/dist (oder: npm --prefix frontend run build:pwa)
npm --prefix frontend run preview -- --host 127.0.0.1 --port 4173   # lokaler PWA-Preview-Server
npm run dev:web                         # Entwicklungsserver http://localhost:1420
```

### Browser-PWA, Offline-Caching & Auf dem iPad installieren (PWA)

* **Subpath-fähiger Build:** `frontend/vite.config.ts` nutzt `base: env.VITE_BASE_PATH || "./"`; `index.html`, `manifest.webmanifest`, `transport.ts` und `sw.js` lösen alle Pfade relativ (`./` bzw. `self.registration.scope`) auf. Damit funktioniert derselbe Build unter `/`, unter `/<repo>/` (GitHub Pages) und in Tauri.
* **WASM-Größe & Optimierung:** `crates/sim-wasm` wird im Release-Profil (`opt-level = "s"`, `lto = true`, zzgl. `wasm-opt` durch `wasm-pack`) gebaut. Die fertige `sim_wasm_bg.wasm` (inkl. aller 288 Klubs, 8.418 Spieler mit EA-SPORTS-FC-27-Detailattributen, 14 Ligen & 6 Pokalen) ist **~4,14 MB roh (4.343.961 Bytes)** bzw. **~817,6 KB gzipped (837.196 Bytes)** groß.
* **Service Worker & Offline-Betrieb (`frontend/public/sw.js`):** Wird ausschließlich im Browser-Produktionsbuild registriert (`./sw.js`, Scope `./`, niemals in Tauri). Precached App-Shell, `manifest.webmanifest`, alle Icons unter `./icons/` sowie `./wasm/sim_wasm.js` + `./wasm/sim_wasm_bg.wasm` relativ zur Scope-URL. Navigations-/HTML-Anfragen laufen **Network-First** (mit Cache-Fallback), gehashte Vite-Assets (`./assets/`) **Cache-First**, WASM/Manifest/Icons **Stale-While-Revalidate**. Externe Vereinslogos (`thesportsdb.com`) werden in einem eigenen Cache (`saison-logos-v1`) zwischengespeichert und offline sauber abgefangen, sodass die App komplett offline startet und Spielstände + Editor-Daten aus **IndexedDB** lädt.
* **Auf dem iPad installieren (PWA):**
  * **Weg A (Empfohlen, dauerhaft mit HTTPS) – GitHub Pages:** Repo pushen, in GitHub unter *Settings → Pages → Source: GitHub Actions* aktivieren (`.github/workflows/deploy-pwa.yml` baut WASM + `frontend/dist` inkl. `.nojekyll` und deployt automatisch). Die URL auf dem iPad in **Safari** öffnen → **Teilen → Zum Home-Bildschirm** → ab dann komplett offline im Vollbild (`display: standalone`, `viewport-fit=cover` + `env(safe-area-inset-*)`).
  * **Weg B – Cloudflare Pages / Netlify:** Build Command `npm --prefix frontend ci && npm --prefix frontend run wasm && npm --prefix frontend run build:web`, Publish Directory `frontend/dist` (`frontend/public/_headers` setzt `application/wasm` & Caching-Header).
  * **Weg C – Direkt vom Windows-PC:** `.\scripts\serve-pwa.ps1` (im WLAN) bzw. `.\scripts\serve-pwa.ps1 -Tunnel` (sofortiges HTTPS fürs iPad via `cloudflared`).
  * **Spielstand-Sync Windows ↔ iPad:** Über das **„Spielstand“**-Modal lassen sich Spielstände jederzeit als JSON exportieren und auf dem anderen Gerät importieren (z. B. via iCloud Drive, AirDrop oder Dateien-App).

### Bekannte Stolpersteine

* **npm 12 reicht `--debug` nicht durch.** `npm run tauri build --debug --no-bundle` ignoriert die Flags bzw. baut
  Release. Verlässlich ist der Direktaufruf der CLI vom **Repo-Root** (`npm run tauri -- --version` zeigt z. B. die npm- statt der Tauri-Version):
  `node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --no-bundle`. (`npm run tauri -- <args>`
  ist im Root als Alias auf dasselbe Skript definiert; die Direktform ist die verlässliche.)
* **`wasm-pack` fehlt** (`wasm-pack` wird nicht erkannt): `wasm-pack` über das offizielle Prebuilt-Release oder `cargo install wasm-pack` in `%USERPROFILE%\.cargo\bin` installieren (niemals Binaries ins Repo committen). Ohne `npm --prefix frontend run wasm` zeigt der Browser-Modus „WASM-Kern nicht verfügbar“; die Desktop-App ist davon unabhängig.
* **Port 1420 belegt:** Vite läuft mit `strictPort`, ein zweiter `dev`-Lauf schlägt fehl. Laufende Instanz beenden.
* **`npm install`-Warnung „install-scripts“ (esbuild postinstall)** ist harmlos; Build funktioniert.
* **CRLF/LF:** Quelldateien liegen teils mit CRLF vor (Windows, Git-Warnung „LF will be replaced by CRLF“ ist
  harmlos). Beim programmatischen Editieren Zeilenenden beachten.
* **Erster Build dauert** (Tauri/WebView2-Abhängigkeiten); danach inkrementell (~30 s).
* Beim Start der Desktop-App bzw. PWA wird automatisch nach einem vorhandenen **Auto-Save** gesucht: existiert
  einer, startet die App direkt im **Liga-Dashboard** der laufenden Saison; andernfalls erscheint der
  **Setup-Screen** (der GameState ist bis zum Klick auf „Starten“ bereits mit allen 13 Wettbewerben und Seed 1
  initialisiert).

---

## 4. Entwicklungs-Workflows

### 4.1 Tests und Checks (vor jedem Commit)

```powershell
cargo fmt --all -- --check              # Formatierung (Fix: cargo fmt --all); Ausgabe leer = ok
cargo test --workspace                  # alle 84 Workspace-Tests (80 in sim-core + 4 in src-tauri)
npm --prefix frontend run check         # svelte-check -> "0 errors" (2 bekannte state_referenced_locally-Warnungen)
cargo check -p sim-wasm --target wasm32-unknown-unknown   # Kern muss WASM-kompatibel bleiben
npm run build:web                       # optional: Vite-Produktionsbuild
```

`cargo clippy -p sim-core` läuft durch, meldet derzeit 28 Warnungen (Bestand, kein Gate). Es gibt keine
Frontend-Unit-Tests. Einzelne Tests: `cargo test -p sim-core --test competitions external_clubs`.
Tests nutzen `GameState::new_embedded(seed)` (alle 13 Wettbewerbe) bzw. `new_embedded_leagues_only(seed)` (nur 8
Ligen, für die klassischen Liga-Tests).

### 4.2 Neue Liga hinzufügen (reine Daten, kein Code)

1. **Liga-Datei** `crates/sim-core/data/leagues/NN_<name>.json` (NN = Anzeigereihenfolge, danach neu sortiert):
   ```json
   {
     "id": "ligue-1", "name": "Ligue 1", "country": "Frankreich", "tier": 1, "season": "2026/27",
     "squad_template": { "gk": 3, "df": 8, "mf": 8, "fw": 6 },
     "clubs": [ { "name": "Paris Saint-Germain", "short": "PSG", "strength": 87, "budget_m": 300 } ]
   }
   ```
   `id` eindeutig; `strength` 1–99; `short`, `budget_m`, `squad_template`, `players` optional.
2. **Spielplan** (optional, sonst Doppelrunde per Kreismethode) `data/schedules/<liga-id>.json`:
   `{"league_id","season","source","matchdays":[{"matchday":1,"matches":[{"home","away","date"}]}]}`.
   Vereinsnamen **exakt** wie in der Liga-Datei. Daten aus TheSportsDB (4.3).
3. **Kader** (optional, sonst generiert) `data/squads/NN_<name>.json` (Format siehe 4.3) mit `league_id` = Liga-`id`.
   Zuordnung über Liga-ID + Vereinsname (exakt).
4. **Build/Test:** `cargo test -p sim-core`. `build.rs` bettet die Dateien automatisch ein. Tests, die „8 Ligen“
   / „13 Wettbewerbe“ zählen (`tests/core.rs::loads_all_eight_leagues`,
   `tests/competitions.rs::default_selection_contains_all_thirteen`) anpassen.
5. **Frontend:** nichts nötig – `catalog`/`overview` liefern die Liga, `Setup.svelte` zeigt sie als Checkbox.
6. Liga-Teilnehmer, die auch in Pokalen spielen (`participants`), müssen namensgleich in der Pokal-Datei stehen.

### 4.3 Neuen Pokal-/Europapokal-Wettbewerb hinzufügen

1. Liga-ID per API suchen (4.4), z. B. `search/league/FA_Cup` → `idLeague`.
2. Spielplan ziehen: `schedule/league/<id>/2026-2027`; daraus Runden/Daten und Teilnehmer ableiten.
3. Datei `crates/sim-core/data/competitions/<slug>.json`:
   ```json
   {
     "id": "dfb-pokal", "name": "DFB-Pokal", "country": "Deutschland", "season": "2026/27",
     "stages": [ {"name":"1. Runde","date":"2026-08-21","survivors":32}, ... {"name":"Finale","date":"2027-05-29","survivors":1} ],
     "participants": ["FC Bayern München", "..."],
     "external_clubs": []
   }
   ```
   * `stages[].survivors` = Anzahl Teams, die **nach** der Runde noch dabei sind (Finale = 1). Pro Runde spielen nur so
     viele Teams, dass diese Zahl erreicht wird, die stärksten bekommen Freilose.
   * `participants`: Anzeigenamen der Vereine aus den Liga-Dateien. Nicht gefundene Namen führen zu einem Fehler.
   * Mit Ligaphase (CL): zusätzlich `"league_phase": {"qualify": 24, "matchdays":[{"matchday":1,"matches":[{home,away,date}]}]}`
     (feste Paarungen) und danach `stages` für die K.o.-Runden.
   * `external_clubs`: `{name, short, strength}` für Teilnehmer ohne Ligaplatz. **Zusätzlich** ihre Kader in
     `data/squads/09_europa.json` (`league_id: "extern"`) ablegen, sonst werden Kader generiert (Fallback).
4. `cargo test -p sim-core`; Zählungen (13 Wettbewerbe) in Tests anpassen. Frontend: keine Änderung nötig.
5. Der Kalender platziert die Runden automatisch per Datum (siehe 5.3).

### 4.4 Daten aktualisieren (TheSportsDB v2)

* **Key:** Premium-Key liegt in `..\.thesportsdb-key` (eine Ebene über dem Repo-Root, d. h.
  `C:\Users\phili\orca\workspaces\fussball-manager\.thesportsdb-key`). **Nie committen/loggen.** Aufruf mit Header
  `X-API-KEY: <key>` gegen die Basis `https://www.thesportsdb.com/api/v2/json/`.
* **Endpunkte** (alle geprüft):

  | Zweck | Pfad |
  |---|---|
  | Liga suchen | `search/league/FA_Cup` (Unterstrich statt Leerzeichen; nicht jeder Name trifft: `DFB-Pokal` liefert „No data found“) |
  | Liga-Details | `lookup/league/<idLeague>` |
  | Alle Ligen | `all/leagues` |
  | Spielplan Saison | `schedule/league/<idLeague>/2026-2027` (Events mit `idHomeTeam`, `idAwayTeam`, `intRound`, `dateEvent`) |
  | Kader (listPlayersByTeamId) | `list/players/<idTeam>` → `{"list":[{idPlayer, strPlayer, strPosition, dateBorn, ...}]}` |
  | Teams der Liga | `list/teams/<idLeague>` – aktuelle Saison 2026/27 (inkl. `strBadge` für `logos.json`) |

  ```powershell
  $k = (Get-Content ..\.thesportsdb-key -Raw).Trim()
  curl.exe -s -H "X-API-KEY: $k" "https://www.thesportsdb.com/api/v2/json/list/players/133604"   # Arsenal
  ```
* **Liga-/Wettbewerbs-IDs (idLeague):**

  | Wettbewerb | ID | | Wettbewerb | ID |
  |---|---|---|---|---|
  | Bundesliga | 4331 | | Ligue 1 | 4334 |
  | 2. Bundesliga | 4399 | | Eredivisie | 4337 |
  | Premier League | 4328 | | Danish Superliga | 4340 |
  | Championship | 4329 | | Eliteserien | 4358 |
  | LaLiga | 4335 | | Primeira Liga | 4344 |
  | LaLiga 2 | 4400 | | Süper Lig | 4339 |
  | Serie A | 4332 | | UEFA Champions League | 4480 |
  | Serie B | 4394 | | UEFA Europa League | 4481 |
  | DFB-Pokal | 4485 | | FA Cup | 4482 |
  | Copa del Rey | 4483 | | Coppa Italia | 4506 |

* **Vorgehen Spielplan:** `schedule/league/<id>/2026-2027` ziehen; nur reguläre Runden (1..N) übernehmen
  (Playoff-/Sonderrunden wie 0/160/170/180 verwerfen); Paarung + Datum nach `data/schedules/<liga>.json`;
  API-Vereinsnamen per `api_team_id` auf die Anzeigenamen der Liga-Datei mappen und bei Abweichung abbrechen. Erwartete Spieltage:
  BL 34, 2. BL 34, PL 38, Championship 46, LaLiga 38, LaLiga 2 42, Serie A 38, Serie B 38.
* **Vorgehen Kader (Delta-Abgleich):** Team-IDs aus `list/teams/<idLeague>` gegen `schedule/league/<id>/2026-2027`
  prüfen und per Delta-Abgleich gegen bestehende `data/squads/*.json` aktualisieren: Auf-/Absteiger zwischen 1. und 2.
  Liga in die Ziel-Kaderdatei verschieben, neue Aufsteiger & CL-Externe vollständig ziehen, bestehende Vereine nur bei
  Kader-Änderungen anfassen, Absteiger entfernen. Roh-Antworten beim Abruf lokal außerhalb des Repos cachen und mit
  ~300 ms Pause drosseln. Vereine mit nur 1 realem Torwart erhalten beim Laden in `data.rs`/`competition.rs`
  automatisch einen zweiten deterministisch generierten Torwart. Je Team `list/players/<idTeam>`; schreiben nach
  `data/squads/NN_<liga>.json`:
  ```json
  { "league_id": "laliga", "source": "...", "clubs": [ { "club": "Girona FC", "api_team_id": "134700",
      "players": [ { "api_id": "34145727", "name": "Paulo Gazzaniga", "position": "TW", "born": "1992-01-02" } ] } ] }
  ```
  **Positions-Mapping (11 deutsche Taktik-Positionen aus `strPosition`):**
  * Direkte Detail-Zuordnung: `Goalkeeper` → `TW`; `Centre-Back`/`Center-Back`/`Central Defender` → `IV`;
    `Left-Back`/`Left Wing-Back` → `LV`; `Right-Back`/`Right Wing-Back` → `RV`; `Defensive Midfield` → `DM`;
    `Attacking Midfield` → `OM`; `Left Midfield` → `LM`; `Right Midfield` → `RM`;
    `Centre-Forward`/`Striker`/`Second Striker` → `ST`; `Left Wing`/`Left Winger` → `LF`;
    `Right Wing`/`Right Winger` → `RF`.
  * Generische API-Werte (deterministisch): `Defender` → `IV`; `Full-back` → per FNV-1a-Hash (`api_id`/Name) auf
    `LV`/`RV`; `Central Midfield`/`Midfielder` → per FNV-1a-Hash 50/50 auf `DM`/`OM`; `Forward`/`Attacker` → `ST`;
    `Winger` → per FNV-1a-Hash 50/50 auf `LF`/`RF`.
  * **Verwerfen:** Manager, (Assistant/Goalkeeping) Coach, CEO, Director, Präsident, leere/unbekannte Position.
* **CL-Externe:** Namen/IDs aus der CL-Ligaphase-Spielplan-Antwort (4480, ab September) holen, Team-IDs der 18 Externen → `squads/09_europa.json`
  mit `"league_id": "extern"` sowie `strBadge` via `lookup/team/<idTeam>` in `frontend/src/lib/logos.json`.
* Namen müssen **exakt** zu den Vereinsnamen in Liga-/Pokal-Dateien passen (Zuordnung per String-Gleichheit).
* **Player-Cartoons (`frontend/src/lib/playerCartoons.json` & `PlayerAvatar.svelte`):** Da v2 `list/players/<idTeam>` das Feld `strCartoon` nicht ausliefert, werden die Player-Cartoon-URLs über den TheSportsDB-v1-Endpunkt `https://www.thesportsdb.com/api/v1/json/<key>/lookup_all_players.php?id=<idTeam>` für alle **288 Vereine** abgerufen (gedrosselt, lokal außerhalb des Repos gecacht). Abdeckung über alle **8.418 Spieler**: **3.155 / 8.418 (37,48 %)** mit `strCartoon` (~274 KB kompakte URL-Map `{ "<api_id>": "<URL>" }`, keine PNGs im Repo/WASM). `PlayerAvatar.svelte` rendert sie im Kader-Modal (`26×26 px`) und Statistik-Center (`40×40 px`) mit `loading="lazy"` und automatischem NVIDIA-Initialen-Fallback bei fehlender Grafik oder Offline-Modus.
* Nach Datenänderung: `cargo test -p sim-core` (prüft u. a. Spielplanvollständigkeit, 18 Externe mit ≥ 18 Spielern,
  ≥ 2 TW je Klub und Logo-Abdeckung in `frontend/src/lib/logos.json`).

### 4.5 Code-Konventionen

* `cargo fmt --all` vor jedem Commit; Kommentare nur dort, wo sie etwas erklären; Doku/Kommentare auf Deutsch.
* **Daten statt Code:** Ligen/Wettbewerbe/Kader/Spielpläne sind JSON in `data/`, nie hartkodiert.
* **Determinismus:** Alles Zufällige läuft über `rng::Rng` (Seed im `GameState`); gleiche Seed + gleiche Eingaben =
  gleiche Saison (Test `simulation_is_deterministic`). Keine Systemzeit, kein `HashMap`-Iterationsreihenfolge-
  Einfluss auf Ergebnisse (sortieren!), keine externen RNG-Crates.
* **Spielerwerte & Künstlername-Regel (EA SPORTS FC 27 + FNV-1a-Fallback):** Alle 9 Kaderdateien (`crates/sim-core/data/squads/*.json`) wurden gegen `players_fc27.csv` (nur `Men's Football`; in `.gitignore`, nicht im Repo) gematcht: **4.320 / 4.958 Spieler (87,13 %)** nutzen echte FC-27-Gesamtstärken (`overall`) und positions-spezifische `PlayerAttributes` (`1..=99`), **638 Spieler (12,87 %)** nutzen den deterministischen FNV-1a-Fallback (`overall = clamp(Vereinsstärke − 12 + h % 19, 30, 95)` + `PlayerAttributes::from_overall`). **Künstlername-Regel:** Ist `common_name` in FC 27 gesetzt (**922 Spieler**, z. B. `Rodri`, `Pedri`, `Vini Jr.`, `Vitinha`, `Koke`, `Lamine Yamal`), gilt `first_name = ""`, `last_name = common_name`, `name = common_name`; sonst `first_name`/`last_name` getrennt und `name = "<first_name> <last_name>"`. `market_value(overall, age)` ist auf echte FC-27-Ratings inkl. abgestufter Veteranen-Faktoren (`32..=34: 0.45`, `35..=37: 0.25`, `>= 38: 0.12`, geklemmt auf `50.000..=250.000.000 €`) kalibriert.
* IDs: `ClubId`/`PlayerId`/`MatchId` sind fortlaufende `u32`; `Ids` zählt über Ligen und Wettbewerbe weiter.
* Neue API-Befehle: in `api.rs::dispatch` ergänzen, Argument-Struct mit `#[derive(Deserialize)]`, im Frontend
  `lib/api/index.ts` + `types.ts` spiegeln, Test in `tests/` hinzufügen.
* Frontend: Svelte-5-Runes (`$state`, `$derived`, `$props`); nur über `api.*` mit dem Kern sprechen.

---

## 5. Datenmodell-Referenz

Alle Typen in `crates/sim-core/src/model.rs` (serde-serialisierbar). Aliase: `ClubId`/`PlayerId`/`MatchId = u32`,
`LeagueId = String`.

| Typ | Felder / Bedeutung |
|---|---|
| `Position` | 11 deutsche Taktik-Positionen: `TW` (Torwart), `IV` (Innenverteidiger), `LV` (Linker Verteidiger), `RV` (Rechter Verteidiger), `DM` (Defensives Mittelfeld), `OM` (Offensives Mittelfeld), `LM` (Linkes Mittelfeld), `RM` (Rechtes Mittelfeld), `ST` (Stürmer), `LF` (Linker Flügelstürmer), `RF` (Rechter Flügelstürmer). `Position::line()` gruppiert in `PositionGroup` (`Torwart`, `Verteidigung`, `Mittelfeld`, `Sturm`); `label_de()` liefert den deutschen Vollnamen. **v1-Save-Aliase:** Custom-`Deserialize` mappt ältere Spielstände mit `"GK"`/`"DF"`/`"MF"`/`"FW"` (sowie englische Bezeichnungen) verlustfrei auf `TW`/`IV`/`DM`/`ST`. |
| `Player` | `id`, `name` (Anzeigename), `first_name` (leer `""` bei Künstlername), `last_name` (Nachname oder `common_name`), `position`, `age`, `birth_date?`, `api_id?` (TheSportsDB-`idPlayer`; generierte Spieler: `None`), `overall` (1–99, FC 27), `market_value` (€, kalibriert `100 Tsd.–180 Mio. €`), `contract_until` (`u16`, Vertragsende-Jahr, `#[serde(default = "default_contract_until")]` = `2029` für v1-Save-Kompat), `attributes` (`PlayerAttributes`, positions-spezifisches Serde-Enum mit v1-Fallback beim Laden alter Saves), `stats` (`PlayerStats`, `#[serde(default)]`, nur serialisiert wenn nicht leer), `suspension?` (`Option<SuspensionStatus>`, `#[serde(default)]`), `injury?` (`Option<InjuryStatus>`, `#[serde(default)]`), `league_yellow_cards` (`u16`, `#[serde(default)]`) |
| `PlayerAttributes` | Intern getaggtes Enum (`kind`: `goalkeeper` \| `defender` \| `midfielder` \| `forward`, alle Werte `u8` in `1..=99`): **TW** 5 Torwartwerte (`diving`, `handling`, `kicking`, `positioning`, `reflexes`); **Verteidigung** 6 Hauptwerte (`pace`, `shooting`, `passing`, `dribbling`, `defending`, `physicality`) + 3 Defensive (`awareness`, `standing_tackle`, `sliding_tackle`); **Mittelfeld** 6 Hauptwerte + 5 Technik (`skill_dribbling`, `curve`, `fk_accuracy`, `long_passing`, `ball_control`); **Angriff** 6 Hauptwerte + 5 Angriff (`crossing`, `finishing`, `heading_accuracy`, `short_passing`, `volleys`). Fließen in `sim.rs` (Teil-Ratings, Torschützen-/Vorlagen-/Zweikampf-/Karten-Gewichte) ein und entwickeln sich in `season.rs` mit `overall` mit. |
| `SuspensionStatus` / `SuspensionReason` | Aktive Spielsperre: `reason` (`red_card` \| `second_yellow` \| `yellow_accumulation`) und `matches_remaining: u8` |
| `InjuryStatus` | Aktive Verletzung: `kind` (z. B. „Muskelverletzung“, „Bänderdehnung“, „Knieverletzung“) und `matches_remaining: u8` |
| `PlayerStats` | Akkumulierte Saisonstatistiken je Spieler: `appearances`, `goals`, `assists`, `yellow_cards`, `red_cards`, `duels_won`, `duels_total` |
| `Club` | `id`, `name`, `short`, `league_id` (`"extern"` bei CL-Externen, sonst Herkunftsliga), `strength` (Grundstärke; Simulation nutzt den Kader), `budget` (€), `players` |
| `Event` | `minute` (0–130), `club_id` (zugeordneter Verein; bei Eigentor der Verein des Spielers), `kind` (flatten) |
| `EventKind` (`type` snake_case) | `goal{scorer, assist?, penalty, own_goal}`, `yellow_card{player}`, `red_card{player}`, `substitution{player_out, player_in}`, `injury{player, injury_kind?, matches_out?}`, `penalty_missed{player}` |
| `MatchStats` | Kompakte Spielstatistiken für simulierte Partien: `home_chances`, `away_chances`, `home_duels_won`, `away_duels_won`, `home_yellow_cards`, `away_yellow_cards`, `home_red_cards`, `away_red_cards` |
| `Formation` / `MatchLineup` | Taktische Grundformation (`4-3-3` / `4-4-2` / `4-2-3-1` mit 11 `FormationSlot`s) und gespeicherte Startaufstellung (`formation`, `starter_ids: Vec<PlayerId>`, exakt 11 eindeutige verfügbare Spieler). Positions-Passung: 100 % Hauptposition, −6 % verwandte Position/Linie, −15 % fremde Linie, −35 % Feldspieler im Tor / TW im Feld. Subtile Formations-Charakteristik (`4-3-3`: +1,5 % ST / −1,0 % ABW; `4-2-3-1`: +1,5 % MF; `4-4-2`: ausgewogen). |
| `Match` | `id`, `league_id` (auch Wettbewerbs-ID), `matchday` (Liga: Spieltag; Pokal: Rundennummer), `home`, `away`, `status` (`scheduled`/`played`), `home_goals`, `away_goals`, `events`, `manual` (Ticker vs. Simulation), `date?`, `step` (Kalenderschritt, 1-basiert), `winner?` (K.o.-Sieger), `stats?` (`Option<MatchStats>`, `#[serde(default)]`), `home_lineup?` / `away_lineup?` (`Option<MatchLineup>`, `#[serde(default)]`, v1-Save-kompatibel) |
| `League` | `id`, `name`, `country`, `tier`, `season`, `clubs`, `fixtures`, `matchday_count` |
| `Round` | `number`, `name`, `date?`, `phase` (`league_phase`/`knockout`), `step`, `survivors`, `generated` (schon ausgelost?), `byes` |
| `Competition` | `id`, `name`, `country`, `season`, `rounds`, `fixtures`, `participants`, `seeds` (Setzreihenfolge), `qualify` (Ligaphase-Qualifizierte, 0 = keine) |
| `Selection` | `leagues: Vec<String>`, `competitions: Vec<String>` (Wettbewerbs-IDs; Teil des Spielstands) |
| `Step` | `label`, `date?`, `league_day?` (Liga-Spieltag k), `rounds: Vec<(Wettbewerbs-ID, Rundennr)>` |
| `GameState` (`state.rs`) | `seed`, `season_year`, `season_history`, `leagues`, `competitions`, `external_clubs`, `selection`, `calendar: Vec<Step>`, `current_matchday` (= aktueller Kalenderschritt, 1-basiert), `transfers`, interner `rng` und ID-Zähler |
| `TransferRecord` | `matchday`, `player_id`, `player_name`, `from_club`, `to_club`, `fee` |
| `MarketFilter` / `MarketEntry` | Filter: `league_id`, `club_id`, `position` (`PositionFilter`: exakte Detail-Position `TW`…`RF` **oder** Positionsgruppe `TW`/`Torwart`, `ABW`/`Verteidigung`, `MF`/`Mittelfeld`, `ST_GRP`/`Sturm`), `min_overall`, `max_value`, `name`, `expiring_only` (`bool`, `contract_until <= season_year + 1`), `limit`; Eintrag = Player (flatten) + `club_id`, `club_name`, `league_id`, `transfer_fee` (Ablöse inkl. Restlaufzeit-Modifikator) |

Wichtige Zusammenhänge:

* `GameState.leagues` enthält nur **gewählte** Ligen; `external_clubs` die Teilnehmer ohne Ligaplatz (18 CL-Externe
  + Vereine nicht gewählter Ligen, die in einem gewählten Pokal spielen – letztere behalten ihre Herkunfts-`league_id`).
  Vereinssuche über Ligen **und** Externe: `club_any(id)`, `find_club_mut(id)`, `find_player(id)`.
* `Match.league_id` ist bei Pokalspielen die Wettbewerbs-ID; `Match.matchday` die Rundennummer; die Zuordnung zum
  Kalender läuft immer über `Match.step`.
* Konstruktoren: `GameState::new(seed, &[liga_json])` (Laufzeit-JSON), `new_with_squads`, `new_full`,
  `new_embedded(seed)`, `new_embedded_with(seed, Option<Selection>)`, `new_embedded_leagues_only(seed)`.

### API-Befehle (`api::dispatch`)

`overview` · `catalog` · `new_game {seed?, leagues?, competitions?}` · `competition {id}` · `last_results {id, matchday?}` ·
`table {league_id}` · `scorers {league_id, limit}` · `stats_center {competition_id?}` · `matchday {league_id?, matchday?}` · `squad {club_id}` ·
`match_report {match_id}` · `step_results {step?}` · `match_lineup_options {match_id}` · `set_match_lineup {match_id, side, formation, starter_ids}` · `clear_match_lineup {match_id, side}` · `submit_match {match_id, events, winner_id?}` · `finish_matchday` · `season_summary` · `advance_season` · `season_history` · `market_search {…MarketFilter, sort_by?, sort_dir?}` ·
`transfer {player_id, to_club_id, fee?}` · `transfers` · `export_state` · `import_state {json}` ·
`export_save_json {name?, saved_at?}` · `import_save_json {json}` · `save_meta` ·
`editor_list_clubs {query?, league?}` · `editor_get_club {club_name}` · `editor_add_player {club_name, first_name?, last_name?, name?, position, birth_date, strength, market_value, attributes}` ·
`editor_remove_player {club_name, player_key}` · `editor_reset_club {club_name}` · `editor_reset_all` ·
`export_custom_db` · `import_custom_db {json}`.
`overview` enthält u. a. `current_matchday`, `max_matchday`, `season_over`, `season_finished`, `season_year`, `season_label`, `next_season_label`, `season_history_count`, `selection`, `current_step`, `calendar`,
`leagues`, `external_clubs`, `competitions`.

### 5.1 Ablauf einer Saison

1. `new_game` (Setup-Screen) baut einen neuen `GameState` mit Seed und `Selection`.
2. `matchday` liefert die Spiele des aktuellen Schritts (Liga + Pokalrunden).
3. Optional pro gewähltem Spiel `submit_match` (Live-Ticker).
4. `finish_matchday` simuliert alle noch offenen Spiele des Schritts, erhöht `current_matchday` und ruft
   `advance_competitions` auf (lost fertige K.o.-Runden aus).
5. Nach dem letzten Schritt: `season_over = true` / `season_finished = true` (Übergang über `season_summary` → `advance_season`).

### 5.2 Simulation (`sim.rs`)

* **Aufstellung & Mannschaftsteile (`select_lineup` / `select_starting_xi`):** Wählt je Spiel eine plausible Startelf (1 TW, 4 ABW, 3–4 MF,
  2–3 ST; 4-4-2 bzw. 4-3-3) ausschließlich aus **verfügbaren** Spielern (gesperrte und verletzte Spieler werden konsequent ausgeschlossen) anhand von `Player.overall` mit leichter Tagesform-/Rotationsvarianz
  (robuster Fallback für dünne Kader inkl. 0–1 TW oder `< 11` verfügbare Spieler ohne Panic). Daraus entstehen die vier Teil-Ratings `gk`, `def`, `mid`, `att`; fehlt ein Leistungsträger, sinkt das jeweilige Teil-Rating spürbar.
* **Stärke, Heimvorteil & Zufall (`simulate_match_with_options`):** Moderater Heimvorteil (`+3.0` Stärkepunkte; `0.0`
  bei neutralen Pokalfinals mit `survivors == 1`) plus glockenförmige Tagesform (`Rng::standard_normal` via
  deterministischer Irwin-Hall-Approximation, Std `5.2`), sodass Favoriten klar häufiger gewinnen, Underdogs bei
  ~15 Stärke-Differenz aber weiterhin ~12–15 % Überraschungssiege erzielen.
* **Disziplin, Verletzungen & Unterzahl (`gen_discipline`, `gen_injuries`):** Gelbe Karten (~1,8/Team, leicht korreliert mit Defensivdruck),
  Gelb-Rot (2. Gelbe für denselben Spieler -> zusätzliche Rote Karte in derselben Minute) und seltene glatte Rote
  Karten (~0,094/Team gesamt). Verletzungen treten in simulierten Spielen mit ~0,14 pro Team/Spiel auf und werden als `EventKind::Injury` mit Minute, Bezeichnung und Dauer (1–6 Spiele) protokolliert. Nach einem Platzverweis oder einer Verletzung erhält der Spieler keine weiteren Ereignisse mehr im selben Spiel; die
  Unterzahl nach Rot dämpft die Torchancen des eigenen Teams (und stärkt den Gegner) proportional zur verbleibenden Spielzeit.
* **Sperren- & Verletzungsregeln (`state.rs::apply_match_consequences`):**
  * **Glatte Rote Karte (`red_card`):** 2–3 Spiele Sperre (deterministisch per RNG: ~70 % 2 Spiele, ~30 % 3 Spiele), gültig in allen Wettbewerben.
  * **Gelb-Rote Karte (`second_yellow`):** 2 Gelbe Karten im selben Spiel → 1 Spiel Sperre; zählt **nicht** zur Liga-Gelb-Akkumulation.
  * **5. Gelbe Karte (`yellow_accumulation`):** Nur einzelne Gelbe Karten im **Ligabetrieb** (`Loc::League`) erhöhen `Player.league_yellow_cards` (Pokal-/CL-Gelbe zählen nicht für die Ligasperre). Bei der 5., 10., 15., … Liga-Gelben erhält der Spieler 1 Spiel Sperre.
  * **Abbau & Heilung:** Pro abgeschlossenem Spiel des Vereins (über alle Wettbewerbe im Kalender) sinkt `matches_remaining` bestehender Sperren und Verletzungen um 1 (bei 0 → `None`). Erst danach werden neue Sperren/Verletzungen aus dem gerade abgeschlossenen Spiel verbucht.
  * **Live-Ticker-Konsistenz:** Karten und Verletzungen aus manuell getickerten Spielen (`submit_match_ext`) werden erst beim Abschluss des Spieltags (`finish_matchday`) **genau einmal** wirksam (keine Doppelzählung; vor dem Speichern entfernte Ereignisse hinterlassen keine Geister-Ausfälle). Bei Live-Ticker-Verletzungen sind Ausfalldauern optional wählbar (Auto / 1 / 2 / 4 / 6 Spiele); fehlende Dauer/Bezeichnung wird deterministisch aufgelöst.
  * **Save-Kompatibilität:** Alle neuen Felder auf `Player` und `EventKind::Injury` tragen `#[serde(default)]`, sodass bestehende `schema_version: 1`-Spielstände weiterhin rückwärtskompatibel laden.
* **Torchancen, Tore & Zweikämpfe:** Torchancen (~10,8/Team im Schnitt) entstehen aus `att + mid` vs. gegnerischem
  `def + mid` + Tagesform + Unterzahl; Tore (~2,77/Spiel) entstehen per Chancenverwertung (`att` vs. gegnerischem
  `gk + def`), sodass stets `chances >= goals` gilt. Jedes Tor wird als `MatchEvent` mit Minute (1–94), Torschütze
  (ST > MF > ABW, gewichtet nach `overall`), ~75 % Vorlagengeber (≠ Schütze), ~9 % Elfmetern (ohne Vorlage) und
  ~2,5 % Eigentoren (ohne Vorlage) protokolliert. Zweikämpfe (~92–124 gesamt, Quoten korreliert mit `mid + def`)
  werden als `MatchStats` am Spiel gespeichert und gemeinsam mit Einsätzen, Toren, Vorlagen und Karten auf
  `Player.stats` akkumuliert.
* **K.o.-Remis & Live-Ticker:** K.o.-Spiele lösen ein Remis weiterhin über `decide_winner` auf; manuell getickerte
  Spiele (`manual == true`) werden von `finish_matchday` niemals überschrieben. Der Spielbericht (`MatchReportModal`)
  ist über `api.matchReport(match_id)` im Dashboard und in der Spieltag-Ansicht abrufbar.

### 5.3 Live-Ticker-Eingabe (`GameState::submit_match_ext`)

Validierung: Spiel existiert, noch `scheduled`, `match.step == current_matchday`; jede `minute ≤ 130`; `club_id` gehört
zu Heim/Auswärts; alle referenzierten Spieler gehören zum Verein (Torschütze, Vorlagengeber ≠ Schütze, bei Eigentor
keine Vorlage, Wechsel mit zwei verschiedenen Spielern). Dann: Ereignisse nach Minute sortieren, Spielstand aus Toren
berechnen, `manual = true`, bei K.o.-Spielen Sieger bestimmen (Remis ohne `winner_id` → gewichteter Zufall).
Karten und Verletzungen aus dem Live-Ticker werden beim Abschluss des Spieltags (`finish_matchday`) genau einmal als Sperren bzw. Verletzungen wirksam; fehlende Verletzungsdauer/-art wird bei `submit_match_ext` deterministisch ergänzt.

### 5.4 Kalender und Schritte (`competition::build_calendar`)

* Ein **Schritt** (`Step`) ist entweder ein Liga-Spieltag oder eine Gruppe von Pokalrunden im selben Zeitfenster. Jeder
  Schritt verhält sich wie ein Spieltag. Mit allen 13 Wettbewerben ergeben sich **74 Schritte** (46 Liga-Spieltage
  = Maximum über alle Ligen [Championship] + 28 Pokalschritte); nur Ligen gewählt → 46.
* **Median-Datum-Logik:** Liga-Spieltag *k* (1..max Spieltage aller gewählten Ligen) liegt am **Median** der
  Spieldaten aller Spiele mit `matchday == k` über alle gewählten Ligen (stabil gegenüber Ausreißern/Nachholspielen).
  Das Ergebnis wird monoton gehalten (Datum ≥ Vorgänger); fehlen Daten, gilt Vorgänger + 7 Tage.
* **Pokalrunden** liegen an ihrem eigenen Datum (`day_number`, Tage seit 1970-01-01). Sortierung:
  `(Tag, Pokal nach Liga am selben Tag, Wettbewerb, Runde)`. Dadurch fällt z. B. ein CL-Mittwoch in die Lücke zwischen
  zwei Liga-Wochenenden.
* **Zusammenfassen:** Pokalrunden verschiedener Wettbewerbe mit höchstens `MERGE_DAYS = 3` Tagen Abstand zur ersten
  Runde der Gruppe werden zu **einem** Schritt (Label „A – Runde · B – Runde“); derselbe Wettbewerb nie doppelt im
  Schritt. Ein Liga-Spieltag beendet die Gruppe.
* Die Schritt-Nummer wird in `Match.step`/`Round.step` zurückgeschrieben. K.o.-Runden haben zunächst keine Spiele
  (`generated = false`) und werden in `advance` ausgelost, sobald die Vorrunde komplett gespielt ist (Setzliste aus
  Ligaphasen-Tabelle bzw. Stärke; Freilose für die Besten, Rest gemischt).

Aktueller Umfang (Seed 1, alle Wettbewerbe): Ligen BL 18 Klubs/34 Spieltage, 2. BL 18/34, PL 20/38, Championship
24/46, LaLiga 20/38, LaLiga 2 22/42, Serie A 20/38, Serie B 20/38. Pokale (Runden, Spiele nach Erzeugung der ersten
Auslosung): CL 13 Runden (8 Ligaphase mit 144 Spielen, 36 Teilnehmer, 24 qualifizieren sich), DFB-Pokal 6, FA Cup 6,
Copa del Rey 6, Coppa Italia 6 (K.o.-Spiele entstehen schrittweise).

### 5.5 Transfers (`transfer.rs`)

`search_market(state, filter)` durchsucht **alle** Vereine (Ligen + `external_clubs`), sortiert nach Marktwert.
`transfer(state, player_id, to_club, fee)`: Standardgebühr = Marktwert; Mindestgebühr `0.9 × Marktwert`
(`MIN_FEE_FACTOR`); Käuferbudget ≥ Gebühr; Kadergröße Verkäufer ≥ `MIN_SQUAD` (16) und Käufer ≤ `MAX_SQUAD` (40);
Budgets werden verschoben und ein `TransferRecord` angelegt. Externe haben Budget aus `default_budget(strength)`.

### 5.6 Spielstand-Format & Persistenz (`save.rs`, `src-tauri/src/storage.rs`, `frontend/src/lib/storage.ts`)

* **Versioniertes Save-Envelope (`sim_core::save::SaveFile`):**
  ```json
  {
    "schema_version": 1,
    "saved_at": "2026-12-15T19:14:00.000Z",
    "meta": {
      "name": "Saison 2026/27 – Spieltag 3",
      "season_label": "2026/27",
      "matchday": 3,
      "total_steps": 74,
      "step_label": "Spieltag 2",
      "competitions_count": 13,
      "matches_played": 93,
      "season_over": false
    },
    "state": { "...": "vollständiger GameState" }
  }
  ```
  `from_save_json` validiert JSON-Syntax, Objektstruktur, `schema_version == 1` und semantische Grundbedingungen
  und liefert klare deutsche Fehlermeldungen ohne Panics. `parse_save_header` liest nur Header/Metadaten für
  schnelles Slot-Listing. Ein voller 13-Wettbewerbe-Spielstand ist nach Schritt 1 ~1,35 MB, zur Halbsaison ~3,06 MB
  und nach kompletter Saison (74 Schritte) ~4,03 MB groß. Ältere v1-Spielstände ohne `stats`-Felder bleiben durch
  `#[serde(default)]` voll rückwärtskompatibel.
* **Tauri-Desktop (`src-tauri/src/storage.rs`):** Speichert im Tauri App-Data-Verzeichnis unter `saves/`
  (`autosave.json` sowie `slots/<sanitized-id>.json`, optional per Umgebungsvariable `FUSSBALL_SAISON_SAVE_DIR`
  für isolierte Tests überschreibbar). Alle Schreibvorgänge erfolgen atomar (`.tmp` → `rename`); Slot-IDs werden
  strikt auf `[a-zA-Z0-9_-]` geprüft (kein Path-Traversal). Tauri-Commands: `save_autosave`, `load_autosave`,
  `get_autosave_info`, `list_save_slots`, `save_slot`, `load_slot`, `delete_slot`.
* **Browser / iPad-PWA (`frontend/src/lib/storage.ts`):** Nutzt **IndexedDB** (Datenbank `fussball-saison-saves`,
  Object Stores `autosave` und `slots`), da große Spielstände (> 1,3 MB) das ~5-MB-`localStorage`-Limit auf iPad
  Safari schnell überschreiten würden.
* **Auto-Save & JSON-Austausch:** Nach jeder zustandsverändernden Aktion (Saisonstart, Live-Ticker-Ergebnis,
  Spieltag-Abschluss, Transfer, Laden/Importieren) wird automatisch gespeichert. Über das Spielstand-Modal
  (`SaveModal.svelte`) lassen sich benannte Slots verwalten sowie portable `.json`-Dateien exportieren und
  importieren.

### 5.7 Statistik-Center (`stats.rs`, `Stats.svelte`)

* **Lese-Aggregation (`stats_center {competition_id?}`):** Berechnet ohne Erweiterung des `SaveFile`-Formats
  (`schema_version: 1`) für `"all"`/`None` oder eine einzelne Liga-/Pokal-ID:
  * **KPIs (`StatsSummary`):** `matches_played`, `total_goals`, `avg_goals_per_match`, `avg_chances_per_match`
    (über Partien mit `MatchStats`), `total_yellow_cards`, `total_red_cards` sowie `highest_scoring_match`
    (`HighlightMatch`, direkt klickbar für `MatchReportModal`).
  * **Spieler-Ranglisten (`PlayerStatRow`):** Vorsortierte Listen für `scorers` (`goals + assists`), `goals`,
    `assists`, `duels` (mit dynamischer Mindest-Zweikampf-Schwelle `duel_min_threshold = clamp(max_duels / 2, 5, 15)`
    gegen 1/1-Ausreißer) und `cards` (`yellow + 3 * red`) inkl. aktuellem Ausfallstatus (`injury`, `suspension`).
    Tore, Elfmeter, Vorlagen und Karten stammen stets exakt aus den abgeschlossenen `Match.events` des Filters;
    Einsätze und Zweikämpfe einzelner Spieler kommen aus dem saisonübergreifenden `Player.stats` (im UI bei
    Einzelwettbewerb-Filter transparent ausgewiesen).
  * **Team-Statistiken (`TeamStatRow`):** Tore, Torchancen (gesamt & Ø), Chancenverwertung (`conversion_pct`,
    sicher `0.0` bei 0 Chancen und auf `0..=100 %` begrenzt), Zweikampfquote (`duel_win_pct`), Gelbe/Rote Karten
    und `fairplay_points` (`yellow + 3 * red`, weniger = fairer).
* **Frontend (`frontend/src/screens/Stats.svelte`):** 4. Haupt-Tab **„Statistiken“** mit Wettbewerbs-Filterleiste,
  KPI-Karten, Umschalter zwischen Spieler-Statistiken (Kategorie-Chips, Positionsfilter, Suche), sortierbaren
  Team-Statistiken und (sobald mindestens eine Saison abgeschlossen wurde) **Saison-Chronik (`Chronik`)** sowie direktem Zugriff auf `MatchReportModal` und `SquadModal`.

### 5.8 Saisonwechsel & Auf-/Abstieg (`season.rs`, `SeasonEndModal.svelte`)

* **Saisonabschluss (`season_summary`):** Sobald `season_finished == true` (`current_matchday > max_matchday`), liefert `season_summary` Meister (inkl. Punkten), Torschützenkönig, Pokalsieger samt Finalergebnis sowie die Auf- & Abstiegs-Bewegungen (`PromotionRelegationEntry`).
* **Auf- & Abstiegsregeln inkl. Relegation & Aufstiegs-Playoffs (`GameState::postseason`):** Immer wenn **beide** Ligen eines Landes aktiv sind, erzeugt `sim-core` nach Abschluss des letzten regulären Kalenderschritts automatisch 2 Postseason-Runden (`PostseasonTie`, `#[serde(default)]` für v1-Save-Kompatibilität) und hängt sie an `calendar` an (`season_finished` wird erst danach `true`). Alle Partien sind vollwertige `Match`-Objekte (Live-Ticker, Startaufstellung, Spielbericht, Simulation):
  * **Deutschland** (`bundesliga` ↔ `bundesliga2`): Plätze **17–18** steigen direkt ab, **1–2** direkt auf. **Relegation** (`relegation-bundesliga`, `RelegationTwoLegged`): **16. Bundesliga vs. 3. 2. Bundesliga** als **Hin- & Rückspiel** (Hinspiel beim Bundesligisten, Rückspiel beim Zweitligisten; Gesamt-Tordifferenz ohne Auswärtstorregel, bei Gleichstand Elfmeterschießen im Rückspiel). Liga-Größen bleiben exakt `18 / 18`.
  * **England** (`premier-league` ↔ `championship`), **Spanien** (`laliga` ↔ `laliga2`) und **Italien** (`serie-a` ↔ `serie-b`): Plätze **18–20** steigen direkt ab, **1–2** direkt auf. **Aufstiegs-Playoffs** (`PromotionPlayoffs`) der Plätze **3–6**: Halbfinale (`3. vs. 6.`, `4. vs. 5.`) → Finale (neutraler Platz) um den 3. Aufstiegsplatz. Liga-Größen bleiben exakt `20 / 24`, `20 / 22`, `20 / 20`.
  * Die 6 Einzel-Ligen ohne 2. Liga (Ligue 1, Eredivisie, Danish Superliga, Eliteserien, Primeira Liga, Süper Lig) sowie isoliert gewählte Ligen überspringen die Postseason sauber ohne Fehler.
  * `PromotionRelegationEntry::playoff_note` (`#[serde(default)]`) hält die Entscheidung kompakt für `SeasonEndModal` und die Chronik in `Stats.svelte` fest; `Dashboard.svelte` markiert Relegations- und Playoff-Ränge (Platz 16 BL, Platz 3 2. BL, Plätze 3–6 Championship/LaLiga 2/Serie B) in Amber samt Legende.
* **Prämien & Budget-Auffrischung:** Moderates Grundbudget für die neue Transferphase (`default_budget / 4`, min. 1 Mio. €) plus Boni für Meister (15 Mio. € Tier 1 / 5 Mio. € Tier 2), Pokalsieger (20 Mio. € CL / 8 Mio. € national), Aufsteiger (10 Mio. €) und Absteiger (3 Mio. €).
* **Spieler-Alterung, Entwicklung, Karriereenden & Nachwuchs (`advance_to_next_season`):**
  * Alle Spieler altern um **+1 Jahr** (`season_year += 1`); `PlayerStats`, `league_yellow_cards`, Sperren und Verletzungen werden zurückgesetzt.
  * Deterministische Stärke-Entwicklung (gedeckt auf `35..=99`): Talente (≤ 22) `+0..+4`, Prime (23–29) `-1..+2`, Erfahrene (30–33) `-2..+1`, Veteranen (≥ 34) `-1..-4` (Torhüter langsamer); Marktwerte werden neu berechnet.
  * Karriereenden ab ~36 (TW ab ~38; sicher ab 40/42) werden durch 17–19-jährige Nachwuchsspieler auf der gleichen Position ersetzt (mit 4–5-Jahres-Vertrag `new_season_year + 4..=5`); zusätzlich garantieren Auffüllregeln mindestens 2 Torhüter und 18 Kaderplätze je Verein.
  * **Vertragslaufzeiten beim Saisonwechsel:** Verträge mit `contract_until <= new_season_year` werden zu einem Großteil realistisch verlängert (`+2..=4` Jahre je nach Alter), während vereinzelte Rand-/Veteranen-Verträge auf `contract_until == new_season_year` (ablösefrei für `0 €` auf dem Transfermarkt) auslaufen, ohne jemals den Mindestkader (18 Spieler / 2 TW) zu unterschreiten (`SeasonRolloverReport::{contracts_renewed, contracts_expired}`).
* **Neuer Spielplan & Pokale:** Alle aktiven Ligen erhalten einen vollständigen Hin- & Rückrunden-Spielplan nach der **Berger-/Kreismethode** (`schedule::round_robin`, `2 * (N - 1)` Spieltage, realistische Daten von Aug `Y` bis Mai `Y+1`). Nationale Pokale nutzen die aktuellen Vereine des Landes; die **UEFA Champions League** qualifiziert dynamisch Titelverteidiger + Top 4 jeder aktiven Tier-1-Liga + europäische Externe und erzeugt die 8 Ligaphasen-Spieltage kollisionsfrei per Kreismethode.
* **Chronik & Save-Kompatibilität:** Jede abgeschlossene Saison wird inkl. `SeasonRolloverReport` in `GameState::season_history` archiviert. `season_year` und `season_history` tragen `#[serde(default)]`, sodass bestehende v1-Spielstände ohne Migration ladbar bleiben.

### 5.9 Datenbank-Editor & Custom-Database-Overlay (`editor.rs`, `EditorModal.svelte`)

* **Overlay-Architektur (`CustomDatabase`, `schema_version: 1`):** Da die 180 Basis-Vereine (`data/squads/*.json`, 8 Ligen + 18 CL-Externe) per `include_str!` eingebettet sind, speichert der Editor dauerhafte Anpassungen als sauberes Overlay je Vereinsname (`added_players: Vec<CustomPlayerEntry>` + `removed_player_keys: Vec<String>` über stabile Schlüssel `api:<api_id>` bzw. `base:<name>|<birth_date>`). Beim Start jeder neuen Saison wendet `GameState::new_with_overrides(...)` das Overlay automatisch auf alle 180 Vereine an.
* **Persistenz:**
  * **Tauri-Desktop (`src-tauri/src/storage.rs`):** Atomar als `<app_data_dir>/custom-db/squad-overrides.json` via `.tmp` → `rename` (optional über `FUSSBALL_SAISON_CUSTOM_DB_DIR` überschreibbar); wird beim App-Start automatisch geladen und bei jeder Editor-Mutation sofort geschrieben.
  * **Browser / iPad-PWA (`frontend/src/lib/storage.ts`):** IndexedDB-Datenbank `fussball-saison-saves` (Version 2), Object Store `custom_db` (`key = "current"`).
* **Strikte Vollständigkeits- & Plausibilitätsprüfung (in `sim-core::editor` + UI):**
  * `name`: getrimmt 2–80 Zeichen, kein Duplikat im selben Verein (Name case-insensitive + gleiches Geburtsdatum).
  * `position`: Pflichtfeld, zwingend eine der 11 deutschen Taktik-Positionen (`TW`, `IV`, `LV`, `RV`, `DM`, `OM`, `LM`, `RM`, `ST`, `LF`, `RF`).
  * `birth_date`: Pflichtfeld, gültiges Kalenderdatum `YYYY-MM-DD` (inkl. Schaltjahr-/Monatstage-Prüfung), Alter zur Startsaison 2026/27 (`2026-08-01`) zwischen `15` und `50` Jahren.
  * `strength`: Pflichtfeld, Ganzzahl `35..=99`.
  * `market_value`: Pflichtfeld, `100_000..=500_000_000` € (`0.1..=500.0` Mio. €; optionaler „Schätzen“-Button im UI schlägt Marktwert & Vertragslaufzeit vor).
  * `contract_until`: Pflichtfeld, Ganzzahl `2027..=2036` (alte Custom-Overrides ohne `contract_until` laden via `#[serde(default = "default_contract_until")]` als `2029` sauber weiter).
* **Entfern-Schutz & Live-Sync:** Verhindert mit deutscher Fehlermeldung, dass ein Verein unter **11 Spieler** oder **0 Torhüter (`TW`)** fällt. Bei laufender Saison werden neue Spieler sicher mit nächster freier `PlayerId` synchronisiert; entfernte Spieler werden im laufenden Spielstand nur entfernt, wenn keine MatchEvent-/Transfer-Referenzen beschädigt werden (andernfalls greift die Entfernung ab der nächsten neuen Saison). Über `editor_reset_club` / `editor_reset_all` lassen sich einzelne Vereine oder die gesamte Datenbank zurücksetzen.

---

## 6. Für KI-Agenten: harte Fakten

* **UI-Skills & Design:** Nutze den `impeccable`-Skill für weitreichende UI/UX-Prüfungen oder Frontend-Design-Anpassungen (vorhanden in .agents/skills). `DESIGN.md` im Repository-Root (NVIDIA-Designsystem) dient als verbindliche Design-Referenz für UI-Arbeiten (Layout, Farben, Typografie, Abstände, Komponenten). UI-Ergebnisse gegen `DESIGN.md` prüfen; keine hartkodierten Hex/px/Font-Werte neben den Tokens!

**Befehle vor jedem Commit (alle müssen grün sein):**

```powershell
cargo fmt --all
cargo test --workspace
npm --prefix frontend run check                          # muss "0 errors" melden
cargo check -p sim-wasm --target wasm32-unknown-unknown  # bei Änderungen an sim-core
```

Commit-Trailer: `Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>`.

**Nie ohne Tests/Anpassung ändern:**

* **Determinismus:** FNV-1a-Formeln in `data.rs::real_squad`, Simulationskonstanten in `sim.rs` (Startelf-Auswahl,
  Heimvorteil `+3.0`, Tagesform-Std `5.2`, Chancen-/Tor-/Disziplin-/Verletzungs-Kalibrierung), Reihenfolge der
  `rng`-Aufrufe (auch das Hinzufügen eines Aufrufs verschiebt alle Folgeergebnisse).
  Test: `simulation_is_deterministic`.
* **`Match.step` / Kalender / `advance`:** `submit_match` prüft `step == current_matchday`; K.o.-Auslosung hängt an
  `round_done`. Tests: `cup_rounds_sit_between_league_days`, `knockout_rounds_are_ordered_and_shrink`,
  `full_season_with_all_competitions_has_champions`.
* **Serialisierung von `GameState`/`model.rs`:** Neue Felder immer mit `#[serde(default)]`, sonst brechen alte
  exportierte Spielstände (`import_state`). Test: `state_roundtrip_and_custom_league`.
* **`sim-core`-Abhängigkeiten:** keine Tauri-, FS-, Thread-, Zeit-, `rand`-Crates (WASM + Determinismus).
* **API-Vertrag:** JSON-Form der Antworten (`api.rs`) und `frontend/src/lib/api/types.ts` müssen synchron bleiben.
* **Vereinsnamen** in Liga-, Schedule-, Squad- und Pokaldateien sind Schlüssel (String-Gleichheit). Umbenennen =
  überall ändern.

**Datenquellen:**

* Alle eingebetteten Daten: `crates/sim-core/data/` (Ligen, Spielpläne, Kader, Wettbewerbe) – Herkunft TheSportsDB v2
  (Kader/Spielpläne/Pokaldaten); `strength`/`budget_m` in den Liga-Dateien und `strength` der Externen sind
  **geschätzt**.
* Der API-Key liegt **außerhalb** des Repos (`..\.thesportsdb-key`); nie in Dateien/Logs/Commits schreiben. Tooling
  (Zieh-Skripte) ist nicht im Repo; Rohdaten in temporären Ordnern danach löschen.

**Bekannte Fallstricke:**

1. **`list/teams/<idLeague>` liefert stets die aktuelle TheSportsDB-Saison** (`strCurrentSeason`, aktuell 2026/27).
   Vor einem Saison-Update immer gegen `schedule/league/<idLeague>/<saison>` abgleichen, damit Team-Anzahlen und
   Spielpläne exakt übereinstimmen.
2. **Positions-Mapping zu eng:** API-Positionen sind fein (`Centre-Back`, `Defensive Midfield`, `Left Winger`,
   `Second Striker`); nur auf Teilstrings mappen. Staff-Rollen (Manager, Coaches, CEO, Director) herausfiltern.
3. **Spielplan-Runden:** Playoff-/Sonderrunden (0, 160, 170, 180 …) nicht als reguläre Spieltage zählen.
4. **Namensmapping:** API-Vereinsnamen weichen von den Anzeigenamen ab („Paris Saint-Germain“ vs. „Paris SG“); bei
   Nichtübereinstimmung abbrechen statt zu raten. „Copa del Rey“ = spanischer Pokal (nicht Coppa Italia).
5. **`npm run tauri build --debug`** reicht die Flags unter npm 12 nicht durch → Direktaufruf (Abschnitt 3).
6. **PowerShell:** `R` ist ein Alias (Invoke-History); in Doppel-Quotes wird `${…}` expandiert; mehrzeilige
   Ersetzungen bei CRLF-Dateien schlagen fehl (vorher normalisieren); `curl` → `curl.exe` verwenden.
7. **Externe Klubs** liegen nicht in `leagues`: Code, der nur über `state.leagues` sucht, übersieht sie (Markt, Kader-
   Modal, Transfers). Immer `club_any`/`find_club_mut`/`find_player` verwenden.
8. `Match.matchday` bedeutet bei Pokalen **Rundennummer**, bei Ligen Spieltag; für den Kalender zählt `Match.step`.
9. `finish_matchday` simuliert **alle** offenen Spiele des Schritts, auch die von Pokalen und nicht angezeigten Ligen
   derselben Auswahl.
10. Die Tauri-App hält **einen** globalen `GameState` im Mutex; Mehrfenster/Mehrspieler sind nicht vorgesehen.
11. **KRITISCH – Strikt isolierte Test-Datenverzeichnisse bei CDP-/Desktop-Tests:** Beim Starten von `fussball-saison.exe` für automatisierte Tests/CDP **IMMER** sowohl `FUSSBALL_SAISON_DATA_DIR` (temporärer Ordner) **als auch** `WEBVIEW2_USER_DATA_FOLDER` (temporärer Ordner) setzen! Niemals ohne diese beiden Umgebungsvariablen gegen das echte `%APPDATA%\de.example.fussballsaison` testen, da sonst Benutzerkonten (`users.json`), geänderte Passwörter und Spielstände des Nutzers überschrieben werden.

---

## 7. Offene Punkte / Roadmap

Nur noch tatsächlich offene Themen (bereits umgesetzt: 2026/27-Datenbasis, 11 deutsche Positionen, stärkebasierte Simulation & Spielbericht, Sperren/Verletzungen, Statistik-Center & Chronik, Saisonwechsel mit Auf-/Abstieg & Alterung, Auto-Save/Slots/Export-Import, Datenbank-Editor, NVIDIA Dark-First UI, Browser-/iPad-PWA, Windows-Release-Installer NSIS/MSI):

| Thema | Offener Punkt |
|---|---|
| **Pokal-Modus** | Pokale und CL-K.o. sind Einzelspiele statt Hin-/Rückspiel; keine Qualifikationsrunden/Amateurklubs; K.o.-Auslosung ist zufällig statt realer Paarungen. |
| **Pokal-Torschützen im Dashboard** | Im Statistik-Center per Wettbewerbsfilter bereits abrufbar; ein eigener Pokal-/CL-Torschützen-Tab im Dashboard fehlt noch. |
| **Transferfenster & KI-Transfers** | Keine zeitlichen Transferfenster, keine automatischen KI-Transfers, Spieler außerhalb der 180 Klubs nicht handelbar. |
| **Tabellen-Tiebreaker** | Derzeit Punkte, Tordifferenz, Tore – kein direkter Vergleich (z. B. für LaLiga/Serie A). |
| **Echte Stärken & Marktwerte** | `strength`/`budget_m` der 180 Vereine sowie alle Spielerstärken und Marktwerte sind deterministisch geschätzt, keine externen Scouting-Daten. |
| **Frontend-Tests & Clippy** | Keine Frontend-Unit-/E2E-Tests; `cargo clippy -p sim-core` meldet derzeit 28 Bestandswarnungen (kein Gate). |

---

## 8. UI: Design-System (NVIDIA + Skeleton 5 + Tailwind 4)

**Stack:** `@skeletonlabs/skeleton` + `@skeletonlabs/skeleton-svelte` 5.0.x (Skeleton für Svelte 5) auf
Tailwind CSS 4 (`@tailwindcss/vite` in `frontend/vite.config.ts`). Verbindliche Design-Referenz ist
`DESIGN.md` (NVIDIA-Designsystem) im Repo-Root.

**Design-Tokens** (`frontend/src/design-tokens.css`, `frontend/src/app.css`, `frontend/index.html`):

- `frontend/src/design-tokens.css` definiert die aus `DESIGN.md` abgeleiteten NVIDIA-Tokens mit Prefix `nv`
  (`--color-nv-*`, `--font-nv-*`, `--text-nv-*`, `--radius-nv-*`, `--spacing-nv-*`) direkt nach
  `@import "tailwindcss";` in `app.css`. Die Font-Tokens nutzen `"NVIDIA-EMEA"` mit Fallback-Stack
  (`"DIN Next", "Inter", "Segoe UI", Arial, system-ui, -apple-system, sans-serif`).
- Maßgeschneidertes Skeleton-Theme `[data-theme="nvidia"]` in `app.css` (ersetzt `mint`), gesetzt per
  `data-theme="nvidia"` und `data-mode="dark"` auf `<html>` (Windows-WebView2 und iPad-PWA sehen identisch aus).
- **Dark-First-Farbhierarchie:** Canvas `#000000` (`--color-nv-surface-dark`), erhöhte Panels/Dialoge `#1a1a1a`
  (`--color-nv-surface-elevated`) mit 1px-Hairlines (`rgba(255,255,255,0.14)` / `--color-nv-hairline-strong`
  `#5e5e5e`), Primärakzent NVIDIA-Grün `#76b900` (`--color-nv-primary`, Hover `#5a8d00`) mit **immer**
  tiefschwarzem Text `#000000` (`--color-nv-on-primary`). Semantik: Fehler/Rot `#e52020`, Warnung/Gelb
  `#ef9100`/`#df6500`, Erfolg `#76b900`/`#3f8500`. `theme-color` in `index.html` und `manifest.webmanifest`
  ist `#000000`.
- **Geometrie & Typografie:** Scharfe technische Kanten (`0px`–`2px` Radius, `--radius-nv-none` /
  `--radius-nv-sm`), keine Drop-Shadows auf Karten (nur 5px Ambient auf sticky Header/Action-Bar),
  NVIDIA-Corner-Square (`bg-nv-primary`) als dezente Panel-Markierung, `tabular-nums` (`nv-num`, `.num`)
  für Spielstände, Tabellen, Minuten, Marktwerte und Stärken.
- **Eigene Utilities in `app.css`:** `touch` (min. 44×44 px, `--min-touch`), `scroll-y`/`scroll-x`,
  `nv-num`, `nv-panel`, `nv-subpanel`, `nv-btn-primary`, `nv-btn-outline`, `nv-btn-neutral`, `nv-btn-danger`,
  `nv-field`, `nv-badge`, `data-table`.

**Komponenten-Konventionen:**

| Element | Klassen |
| --- | --- |
| Button | `nv-btn-primary` (primär `#76b900`/`#000000`), `nv-btn-outline` (sekundär, grüner Rahmen), `nv-btn-neutral` (neutral), `nv-btn-danger` (destruktiv) |
| Navigation / Tabs | Scharfe `2px`-Tabs mit `#76b900`-Indikator (Header: `border-b-2 border-nv-primary`; Wettbewerbs-Tabs: `bg-nv-primary text-nv-on-primary`) |
| Panel / Card | `nv-panel` (`#1a1a1a` + 1px Hairline + `2px` Radius), verschachtelte Box `nv-subpanel` (`#111111`) |
| Tabelle | `<div class="scroll-x rounded-[2px] border border-white/12"><table class="data-table">`, Zahlenspalten `class="num"` |
| Badge | `nv-badge` mit Token-Farben (`bg-nv-primary text-nv-on-primary` oder neutral `#111111` + Hairline) |
| Formular | `nv-field` (`input`/`select`, `min-h-11`, `#76b900`-Fokusrahmen), Checkbox mit `accent-[#76b900]` |
| Logos | `Logo.svelte` (dezenter Kontrast-Drop-Shadow auf Dunkel) und `CompLogo.svelte` (optional `framed` auf `bg-white/95`) |
| Modal | Skeleton `Dialog` + `Portal` (siehe `lib/SquadModal.svelte`): Backdrop-Tap und Escape schließen, Inhalt `scroll-y`, `max-w-4xl` |

**Regeln:** Touch-Targets ≥ 44 px (`touch`); keine Hover-only-Interaktion; breite Tabellen immer in `scroll-x`;
Layout mobil-first, Zweispaltigkeit erst ab `lg:`/`xl:`; Listen mit `max-h-[70vh] scroll-y`; keine Emojis als
UI-Icons (stattdessen scharfe Inline-SVGs).

**Visuell prüfen (IMMER isoliert!):** Debug-/Release-Build zwingend mit isolierten Temp-Verzeichnissen starten (`FUSSBALL_SAISON_DATA_DIR=<temp-data>`, `WEBVIEW2_USER_DATA_FOLDER=<temp-wv2>`, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`) und per Chrome DevTools Protocol (`http://127.0.0.1:9222/json` → `Page.captureScreenshot`, `Emulation.setDeviceMetricsOverride` z. B. 820×1180 für iPad hochkant) Screenshots erzeugen. Niemals das echte `%APPDATA%\de.example.fussballsaison` berühren.
