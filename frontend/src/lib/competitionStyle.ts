// Logo-Ersatz (Emoji) und Markenfarben je Wettbewerb. Unbekannte IDs (neue Ligen) bekommen einen Standard.
interface Style { icon: string; from: string; to: string }

const styles: Record<string, Style> = {
  bundesliga: { icon: "⚽", from: "#d20515", to: "#5c0209" },
  bundesliga2: { icon: "⚽", from: "#e4572e", to: "#5a1d0b" },
  "premier-league": { icon: "⚽", from: "#3d195b", to: "#14061f" },
  championship: { icon: "⚽", from: "#1f4e9c", to: "#0a1d3d" },
  laliga: { icon: "⚽", from: "#ee8707", to: "#5a3200" },
  laliga2: { icon: "⚽", from: "#b8312f", to: "#4a1110" },
  "serie-a": { icon: "⚽", from: "#0a7a5a", to: "#032d22" },
  "serie-b": { icon: "⚽", from: "#1a73b8", to: "#062b47" },
  "ligue-1": { icon: "⚽", from: "#091c3e", to: "#040d1f" },
  eredivisie: { icon: "⚽", from: "#f36c21", to: "#5c2607" },
  superliga: { icon: "⚽", from: "#c8102e", to: "#4a0611" },
  eliteserien: { icon: "⚽", from: "#003087", to: "#00143a" },
  "primeira-liga": { icon: "⚽", from: "#006633", to: "#002914" },
  "super-lig": { icon: "⚽", from: "#e30a17", to: "#550409" },
  "pro-league": { icon: "⚽", from: "#e30613", to: "#4a0207" },
  "chance-liga": { icon: "⚽", from: "#11457e", to: "#071f3b" },
  "super-league-1": { icon: "⚽", from: "#0d5eaf", to: "#05264a" },
  "austrian-bundesliga": { icon: "⚽", from: "#ed2939", to: "#5c0b12" },
  "scottish-premiership": { icon: "⚽", from: "#005eb8", to: "#00264d" },
  ekstraklasa: { icon: "⚽", from: "#dc143c", to: "#540717" },
  "champions-league": { icon: "🏆", from: "#0e2a6d", to: "#050f2b" },
  "europa-league": { icon: "🏆", from: "#f37021", to: "#5c2606" },
  "dfb-pokal": { icon: "🏆", from: "#9b1c1c", to: "#3b0a0a" },
  "fa-cup": { icon: "🏆", from: "#a3122a", to: "#37040f" },
  "copa-del-rey": { icon: "🏆", from: "#c28a00", to: "#4a3500" },
  "coppa-italia": { icon: "🏆", from: "#1c5fb0", to: "#08224a" },
};

export const styleFor = (id: string, kind: "league" | "cup"): Style =>
  styles[id] ?? { icon: kind === "cup" ? "🏆" : "⚽", from: "#2f6f55", to: "#0f2a20" };
