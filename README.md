# Fussball Saison – Architektur-Grundgerüst

Interaktive Saison-Simulation (kein klassischer Manager): Pro Spieltag wählt man einzelne Spiele aus und
bestimmt das Ergebnis per Live-Ticker-Eingabe (Tore mit Minute/Schütze/Vorlage, Karten, Wechsel, Verletzung,
verschossene Elfmeter). Alle übrigen Spiele werden stärkebasiert (xG-ähnlich, Poisson) simuliert.
Dazwischen: Liga-Dashboard (Tabelle, Ergebnisse, Torschützen) und Transfermarkt.

## Architektur

```
crates/sim-core   reine Rust-Lib (serde + serde_json, kein Tauri/FS/Threads) – Kern, WASM-tauglich
  data/leagues/   Ligadefinitionen als JSON (werden per build.rs eingebettet)
  src/model.rs    Liga/Verein/Spieler/Spiel/Ereignis      src/sim.rs       Ergebnis- und Ereignissimulation
  src/data.rs     JSON -> Modell, Kadergenerierung        src/schedule.rs  Hin-/Rückrunde (Kreismethode)
  src/table.rs    Tabelle, Torschützen                    src/transfer.rs  Marktsuche, Transfers
  src/state.rs    GameState: Ticker-Eingabe, Spieltag abschließen
  src/api.rs      dispatch(state, "befehl", json) -> json  (einzige Schnittstelle nach außen)
crates/sim-wasm   wasm-bindgen-Hülle: call(cmd, args_json) -> json
src-tauri         Tauri 2: ein Command `sim_call` -> sim_core::api::dispatch
frontend          Svelte 5 + Vite + TS (Dashboard, Spieltag/Ticker, Transfermarkt)
  src/lib/api     dünne API-Schicht; Transport = Tauri-Command ODER WASM (Auto-Erkennung)
```

Wichtig: Das Frontend spricht ausschließlich `api.*` (`frontend/src/lib/api`). Welcher Transport dahinter liegt
(`__TAURI_INTERNALS__` vorhanden -> Tauri, sonst WASM), ist in `transport.ts` gekapselt. Alle Befehle:
`overview, new_game, table, scorers, matchday, squad, submit_match, finish_matchday, market_search, transfer,
transfers, export_state, import_state`. Der Spielstand ist serialisierbar (`export_state`/`import_state`);
Persistenz (Datei/IndexedDB) ist Sache der Shell.

Spielablauf: `matchday` -> `submit_match` (Ereignisliste; der Spielstand wird aus den Tor-Ereignissen
abgeleitet, Eigentore zählen für den Gegner) für gewählte Spiele -> `finish_matchday` simuliert den Rest aller
Ligen und rückt zum nächsten Spieltag vor. Ligen mit weniger Spieltagen sind früher fertig.

## Build / Run

Voraussetzungen: Rust (stable), Node ≥ 20; für Tauri unter Windows WebView2 + MSVC Build Tools.

```sh
cargo test -p sim-core                 # Kern-Tests (Ligen laden, Saison, Ticker, Transfers, Determinismus)
npm run setup                          # Frontend-Abhängigkeiten (npm --prefix frontend install)

# Desktop (Tauri 2) – vom Repo-Root aus
node frontend/node_modules/@tauri-apps/cli/tauri.js dev
node frontend/node_modules/@tauri-apps/cli/tauri.js build

# Browser/PWA (ohne Tauri): Kern als WASM bauen, dann Vite starten
rustup target add wasm32-unknown-unknown
npm run wasm                           # benötigt wasm-pack (cargo install wasm-pack) -> frontend/public/wasm/
npm run dev:web                        # http://localhost:1420 ; Produktion: npm run build:web
```

PWA: `frontend/public/manifest.webmanifest` + `sw.js` (Service Worker, nur im Produktions-Browser-Build registriert).

## Liga hinzufügen

Neue Datei `crates/sim-core/data/leagues/NN_name.json` anlegen – kein Code nötig (`build.rs` bettet alle
`*.json` des Ordners ein; die Dateinamen-Reihenfolge ist die Anzeigereihenfolge):

```json
{
  "id": "ligue-1", "name": "Ligue 1", "country": "Frankreich", "tier": 1, "season": "2025/26",
  "squad_template": { "gk": 3, "df": 8, "mf": 8, "fw": 6 },
  "clubs": [
    { "name": "Paris Saint-Germain", "short": "PSG", "strength": 87, "budget_m": 300 },
    { "name": "Olympique Marseille", "strength": 74 }
  ]
}
```

* Optional: Spielplan in `crates/sim-core/data/schedules/<liga-id>.json` (`{"league_id", "matchdays":[{"matchday":1,
  "matches":[{"home","away","date"}]}]}`, Vereinsnamen exakt wie in der Liga-Datei). Ohne Spielplandatei wird eine
  Doppelrunde generiert.
* `id` eindeutig; `strength` 1–99 steuert generierte Kader (Spielerstärke, Marktwert aus Stärke + Alter).
* Optional pro Verein: `short`, `budget_m` (Mio. €), `players: [{name, position, age, overall, market_value?}]`
  für einen expliziten Kader statt Generierung; `squad_template` ist optional (Default 3/8/8/6).
* Zur Laufzeit lassen sich Ligen auch ohne Einbettung laden:
  `GameState::new(seed, &[json_strings])`.

## Datenverifikation (Saison 2025/26)

Vereine und Spielpläne wurden gegen TheSportsDB (v2-API, Premium-Key, nicht im Repo) geprüft:
`schedule/league/<idLeague>/2025-2026` je Liga (IDs: BL 4331, 2. BL 4399, PL 4328, Championship 4329, LaLiga 4335,
LaLiga 2 4400, Serie A 4332, Serie B 4394). Aus den regulären Runden (1..N; Playoff-Runden wie 0/160/170/180
ausgeschlossen) wurde die Teilnehmermenge je Liga gebildet und 1:1 mit den Vereinen der Liga-Dateien abgeglichen
(Mapping API-Name -> Anzeigename, Abbruch bei Abweichung). `list/teams` taugt dafür nicht: es liefert die aktuelle
Saison 2026/27 (Auf-/Absteiger). Ergebnis: alle 8 Vereinslisten stimmten; es waren keine Korrekturen nötig.
Aus den Events entstanden die `data/schedules/*.json` (nur Paarung, Spieltag, Datum; keine Ergebnisse):
BL 34, 2. BL 34, PL 38, Championship 46, LaLiga 38, LaLiga 2 42, Serie A 38, Serie B 38 Spieltage
(jeweils vollständig, keine Duplikate).

### Echte Kader (TheSportsDB)

`data/squads/<liga>.json` (eingebettet via `build.rs` als `EMBEDDED_SQUADS`, Zuordnung über Liga-ID + Vereinsname;
Vereine ohne Eintrag bekommen weiterhin generierte Kader). Quelle: v2 `list/players/<idTeam>` je Verein; die Team-IDs
stammen aus `idHomeTeam`/`idAwayTeam` des 2025/26-Spielplans (nicht aus `list/teams`, das 2026/27 liefert).
Gespeichert werden `api_id`, Name, Position (GK/DF/MF/FW) und Geburtsdatum (Alter relativ zum 01.08.2025).
Positions-Mapping: Goalkeeper -> GK; Defender, Centre-Back, Left/Right-Back, Full-back -> DF; Midfielder,
Central/Attacking/Defensive/Left/Right Midfield -> MF; Forward, Attacker, Centre-Forward, Wingers, Second Striker -> FW.
Nicht-Spieler (Manager, Coaches, Präsidenten, CEO, leere Position) werden verworfen.
Spieler: BL 480, 2. BL 502, PL 548, Championship 667, LaLiga 522, LaLiga 2 556, Serie A 558, Serie B 617.
Stärke und Marktwert liefert die API nicht: sie werden deterministisch aus FNV-1a(Name|Verein), Vereinsstärke und
Alter berechnet (stabil über Neustarts). Die Kader sind so unvollständig wie TheSportsDB (einige Vereine <20 Spieler,
einzelne ohne/mit nur einem Torwart).

## Stand / offene Punkte

* Ligen: reale Vereine, Spielpläne und Kader 2025/26 (verifiziert, s. o.); Stärken und
  Marktwerte sind deterministisch generierte Platzhalter.
* Kein Saisonwechsel (Auf-/Abstieg, neue Saison), keine Alterung/Vertragslaufzeiten, keine Transferfenster/KI-Transfers.
* Verletzungen/Sperren/Wechsel sind reine Ticker-Daten ohne Einfluss auf spätere Simulationen; Aufstellungen fehlen.
* Tabellen-Tiebreaker: Punkte, Tordifferenz, Tore (kein direkter Vergleich).
* Kein Speichern auf Platte (nur `export_state`/`import_state`); WASM-Build benötigt `wasm-pack`; keine Frontend-Tests.
* PWA-Offline: Service Worker cached nur grob (Network-first); Icons sind Platzhalter.
