// Kürzel, Akzentfarben und kurze Beschreibungen für alle Wettbewerbe im FS27-Wizard & Accordion.
export interface CompetitionMeta {
  code: string;
  accent: string;
  summary: string;
}

const META: Record<string, CompetitionMeta> = {
  bundesliga: {
    code: "DE1",
    accent: "#DC052D",
    summary: "18 Vereine · 34 Spieltage · Top 4 für die Champions League, Platz 16 Relegation.",
  },
  bundesliga2: {
    code: "DE2",
    accent: "#F59E0B",
    summary: "18 Vereine · 34 Spieltage · Platz 1–2 direkter Aufstieg, Platz 3 Relegation.",
  },
  "premier-league": {
    code: "ENG",
    accent: "#8B5CF6",
    summary: "20 Vereine · 38 Spieltage · Englands Topliga mit 4 Champions-League-Plätzen.",
  },
  championship: {
    code: "EN2",
    accent: "#3B82F6",
    summary: "24 Vereine · 46 Spieltage · Platz 1–2 Aufstieg, Platz 3–6 Aufstiegs-Playoffs.",
  },
  laliga: {
    code: "ESP",
    accent: "#F59E0B",
    summary: "20 Vereine · 38 Spieltage · Spaniens erste Liga mit 4 Champions-League-Plätzen.",
  },
  laliga2: {
    code: "ES2",
    accent: "#EF4444",
    summary: "22 Vereine · 42 Spieltage · Platz 1–2 direkter Aufstieg, Platz 3–6 Playoffs.",
  },
  "serie-a": {
    code: "ITA",
    accent: "#10B981",
    summary: "20 Vereine · 38 Spieltage · Italiens Scudetto-Rennen mit 4 CL-Plätzen.",
  },
  "serie-b": {
    code: "IT2",
    accent: "#38BDF8",
    summary: "20 Vereine · 38 Spieltage · Platz 1–2 Aufstieg, Platz 3–6 Aufstiegs-Playoffs.",
  },
  "ligue-1": {
    code: "FRA",
    accent: "#3B82F6",
    summary: "18 Vereine · 34 Spieltage · Frankreichs Topliga mit 3 Champions-League-Plätzen.",
  },
  eredivisie: {
    code: "NED",
    accent: "#F97316",
    summary: "18 Vereine · 34 Spieltage · Niederländische Spitzenliga mit 2 CL-Plätzen.",
  },
  superliga: {
    code: "DEN",
    accent: "#E11D48",
    summary: "Dänemarks höchste Spielklasse um die nationale Meisterschaft.",
  },
  eliteserien: {
    code: "NOR",
    accent: "#2563EB",
    summary: "Norwegens erste Liga im regulären Meisterschaftsmodus.",
  },
  "primeira-liga": {
    code: "POR",
    accent: "#16A34A",
    summary: "18 Vereine · 34 Spieltage · Portugals Topliga mit 2 CL-Plätzen.",
  },
  "super-lig": {
    code: "TUR",
    accent: "#DC2626",
    summary: "Türkeis höchste Spielklasse mit packendem Titelkampf und 2 CL-Plätzen.",
  },
  "pro-league": {
    code: "BEL",
    accent: "#EAB308",
    summary: "Belgiens Jupiler Pro League mit 2 Champions-League-Startplätzen.",
  },
  "chance-liga": {
    code: "CZE",
    accent: "#1D4ED8",
    summary: "Tschechiens erste Liga im Kampf um Meisterschaft und Europapokal.",
  },
  "super-league-1": {
    code: "GRE",
    accent: "#0284C7",
    summary: "Griechenlands höchste Liga mit Traditionsklubs aus Athen, Piräus & Thessaloniki.",
  },
  "austrian-bundesliga": {
    code: "AUT",
    accent: "#EF4444",
    summary: "Österreichs Bundesliga um den Meisterteller und internationale Plätze.",
  },
  "scottish-premiership": {
    code: "SCO",
    accent: "#2563EB",
    summary: "Schottlands Premiership rund um Old Firm und europäische Qualifikation.",
  },
  ekstraklasa: {
    code: "POL",
    accent: "#DC2626",
    summary: "Polens Ekstraklasa mit intensiven Duellen um Titel und Klassenerhalt.",
  },
  "champions-league": {
    code: "UCL",
    accent: "#3B82F6",
    summary: "UEFA Champions League · 36-Team-Ligaphase gefolgt von Playoffs & K.o.-Runden bis zum Finale.",
  },
  "europa-league": {
    code: "UEL",
    accent: "#F97316",
    summary: "UEFA Europa League · Ligaphase & internationale K.o.-Duelle bis zum Endspiel.",
  },
  "dfb-pokal": {
    code: "DFB",
    accent: "#76B900",
    summary: "Deutscher Pokalwettbewerb · K.o.-Runden von der 1. Runde bis zum Finale in Berlin.",
  },
  "fa-cup": {
    code: "FAC",
    accent: "#EF4444",
    summary: "Englands ältester Pokalwettbewerb · K.o.-Modus mit Vereinen aus beiden Ligen.",
  },
  "copa-del-rey": {
    code: "CDR",
    accent: "#EAB308",
    summary: "Spaniens Königspokal · K.o.-Wettbewerb mit LaLiga- und LaLiga2-Teilnehmern.",
  },
  "coppa-italia": {
    code: "CIT",
    accent: "#0EA5E9",
    summary: "Italiens nationaler Pokalwettbewerb · K.o.-Duelle bis ins Endspiel.",
  },
};

export function metaFor(id: string, kind: "league" | "cup"): CompetitionMeta {
  return (
    META[id] ?? {
      code: id.slice(0, 3).toUpperCase(),
      accent: kind === "cup" ? "#76B900" : "#76B900",
      summary:
        kind === "cup"
          ? "Nationaler oder internationaler Pokalwettbewerb im K.o.-Format."
          : "Nationale Fußballliga im Hin- und Rückrunden-Modus.",
    }
  );
}

export function shortRoundCode(roundName?: string | null, phase?: "league_phase" | "knockout"): string {
  if (phase === "league_phase") return "LP";
  const n = (roundName ?? "").toLowerCase();
  if (n.includes("finale") && !n.includes("halb") && !n.includes("viertel") && !n.includes("achtel")) return "FIN";
  if (n.includes("halb")) return "HF";
  if (n.includes("viertel")) return "VF";
  if (n.includes("achtel")) return "AF";
  if (n.includes("playoff") || n.includes("zwischen")) return "PO";
  const numMatch = n.match(/(\d+)/);
  if (numMatch) return `R${numMatch[1]}`;
  return "KO";
}
