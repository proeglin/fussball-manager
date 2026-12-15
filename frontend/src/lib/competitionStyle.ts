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
  "champions-league": { icon: "🏆", from: "#0e2a6d", to: "#050f2b" },
  "dfb-pokal": { icon: "🏆", from: "#9b1c1c", to: "#3b0a0a" },
  "fa-cup": { icon: "🏆", from: "#a3122a", to: "#37040f" },
  "copa-del-rey": { icon: "🏆", from: "#c28a00", to: "#4a3500" },
  "coppa-italia": { icon: "🏆", from: "#1c5fb0", to: "#08224a" },
};

export const styleFor = (id: string, kind: "league" | "cup"): Style =>
  styles[id] ?? { icon: kind === "cup" ? "🏆" : "⚽", from: "#2f6f55", to: "#0f2a20" };
