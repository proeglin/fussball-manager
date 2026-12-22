import type { AchievementCardView, AchievementCategory, CardRarity } from "./api";

/**
 * Optionaler externer Resolver für künftige Sammelkarten-Medien-DLCs (`cards-media`).
 * Wenn ein DLC lokale Object-URLs / Asset-URLs bereitstellt, kann er sich hier registrieren.
 */
type CardAssetOverrideResolver = (normalizedPath: string) => string | null;

let dlcAssetResolver: CardAssetOverrideResolver | null = null;

export function registerCardMediaDlcResolver(resolver: CardAssetOverrideResolver | null): void {
  dlcAssetResolver = resolver;
}

/**
 * Löst relative Karten-Asset-Pfade (`cards/card_04.webp`, `cards/card_04_reveal.mp4`, …)
 * sauber gegen ein optionales `cards-media`-DLC oder `import.meta.env.BASE_URL` auf.
 */
export function resolveCardAssetUrl(path?: string | null): string | null {
  if (!path) return null;
  const trimmed = path.trim();
  if (!trimmed) return null;
  if (/^(https?:|blob:|data:|asset:)/i.test(trimmed)) return trimmed;

  const normalized = trimmed.replace(/^\.?\//, "");
  if (dlcAssetResolver) {
    const dlcUrl = dlcAssetResolver(normalized);
    if (dlcUrl) return dlcUrl;
  }

  if (trimmed.startsWith("/")) return trimmed;
  const base = import.meta.env.BASE_URL || "/";
  return `${base.replace(/\/$/, "")}/${normalized}`;
}

export interface OriginRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface UnlockToastNotice {
  id: string;
  card: AchievementCardView;
  rarity: CardRarity;
  rarityLabel: string;
  categoryLabel?: string;
  description?: string;
  /** Kurze historische Orts-/Jahreszeile (optional). */
  historicalBadge?: string;
  /** True wenn es eine reine Vorschau aus den Einstellungen ohne Profil-Freischaltung ist. */
  isPreview?: boolean;
}

export interface CardShowcaseRequest {
  achievementId: string;
  card: AchievementCardView;
  rarity: CardRarity;
  rarityLabel: string;
  categoryLabel?: string;
  description?: string | null;
  unlockedAtIso?: string | null;
  contextNote?: string | null;
  /** True wenn es eine reine Vorschau aus den Einstellungen ohne Profil-Freischaltung ist. */
  isPreview?: boolean;
  /** True wenn aus dem Sammelalbum geöffnet. */
  fromAlbum?: boolean;
  /** Start-Geometrie des Top-Right-Popups für die flüssige FLIP-Expand-Animation. */
  originRect?: OriginRect | null;
}

export interface ImmersiveRevealRequest {
  achievementId: string;
  card: AchievementCardView;
  rarity: CardRarity;
  rarityLabel: string;
  /** Kurze historische Orts-/Jahreszeile für die Bauchbinde (optional). */
  historicalBadge?: string;
  /** True bei Vorschau (Einstellungen) oder Replay (Album) -> darf direkt mit Ton starten. */
  userInitiated?: boolean;
  /** True wenn es eine reine Prototyp-Vorschau ohne Freischaltung ist. */
  isPreview?: boolean;
  /** Start-Geometrie des Top-Right-Popups für die flüssige Expand-Animation ins Vollbild. */
  originRect?: OriginRect | null;
}

export function rarityLabelFor(rarity: CardRarity): string {
  switch (rarity) {
    case "legend":
      return "Legendär";
    case "epic":
      return "Episch";
    case "rare":
      return "Selten";
    default:
      return "Gewöhnlich";
  }
}

export function categoryLabelFor(category: AchievementCategory): string {
  switch (category) {
    case "season":
      return "Saison";
    case "matchday":
      return "Spieltag";
    case "transfer_market":
      return "Transfermarkt";
    case "statistics":
      return "Statistiken";
    case "tournaments":
      return "Historische Turniere";
    case "editor":
      return "Editor";
    case "secret":
      return "Geheimnis";
  }
}

export function extractHistoricalBadge(card: AchievementCardView): string {
  if (card.card_id === "card_04") {
    return "WM 1986 · MEXIKO";
  }
  const yearMatch = card.flavor_text.match(/^(\d{4}(?:[‑–-]\d{2,4})?)/);
  if (yearMatch) {
    return `${yearMatch[1]} · ${card.subtitle.toUpperCase()}`;
  }
  return card.subtitle.toUpperCase();
}

export interface SubtitleCue {
  text: string;
  startSec: number;
  endSec: number;
}

const GERMAN_ABBREV_RE =
  /(?:^|[\s(„"'])(?:z|B|bzw|ca|Mio|Mrd|Nr|St|Dr|Prof|usw|etc|mind|max|inkl|ggf|evtl|v|u|a|d|h|S|Jh|Min|Sek)\.$/i;

/**
 * Zerlegt einen deutschen Beschreibungstext sauber in Sätze, ohne nach
 * Datumsangaben / Ordinalzahlen (`25. Juni`, `2. Dezember`, `94. Minute`, `1. FC`)
 * oder gängigen Abkürzungen (`z. B.`, `Mio.`) zu trennen.
 */
function splitGermanSentences(text: string): string[] {
  const cleaned = text.replace(/\s+/g, " ").trim();
  if (!cleaned) return [];

  const sentences: string[] = [];
  let start = 0;

  for (let i = 0; i < cleaned.length; i++) {
    const ch = cleaned[i];
    if (ch !== "." && ch !== "!" && ch !== "?") continue;

    // Optionale schließende Anführungszeichen / Klammern hinter dem Satzzeichen einschließen
    let endIdx = i + 1;
    while (endIdx < cleaned.length && /[“"»’')\]}]/.test(cleaned[endIdx])) {
      endIdx++;
    }

    // Satzende erfordert danach Leerzeichen oder Textende
    if (endIdx < cleaned.length && !/\s/.test(cleaned[endIdx])) {
      continue;
    }

    if (ch === ".") {
      const beforeDot = cleaned.slice(start, i + 1);
      // Nicht nach Zahl + Punkt trennen (z. B. "25. Juni", "2. Dezember", "1. FC", "94. Minute")
      if (/\d\.$/.test(beforeDot)) continue;
      // Nicht nach bekannten deutschen Abkürzungen trennen
      if (GERMAN_ABBREV_RE.test(beforeDot)) continue;
    }

    const segment = cleaned.slice(start, endIdx).trim();
    if (segment) {
      sentences.push(segment);
    }
    start = endIdx;
    while (start < cleaned.length && /\s/.test(cleaned[start])) {
      start++;
    }
    i = start - 1;
  }

  const tail = cleaned.slice(start).trim();
  if (tail) {
    sentences.push(tail);
  }
  return sentences;
}

/**
 * Erstellt getimte Kino-Untertitel-Cues für das Videofenster (`0,25 s` bis kurz vor Freeze).
 * - Kurze Texte (`<= 125` Zeichen oder nur 1 Satz) bleiben ein einzelner Cue.
 * - Längere Texte (`> 125` Zeichen mit 2+ Sätzen) werden in 2–3 ausgewogene Satz-Cues
 *   proportional zur Zeichenlänge aufgeteilt, mit kurzem Crossfade-Puffer dazwischen.
 */
export function buildSubtitleCues(text: string, totalDurationSec: number): SubtitleCue[] {
  const trimmed = text.replace(/\s+/g, " ").trim();
  if (!trimmed) return [];

  const safeDuration =
    Number.isFinite(totalDurationSec) && totalDurationSec > 1 ? totalDurationSec : 10.2;
  const windowStart = 0.25;
  const singleEnd = Math.max(windowStart + 0.5, safeDuration - 0.15);

  const rawSentences = splitGermanSentences(trimmed);
  if (trimmed.length <= 125 || rawSentences.length <= 1) {
    return [{ text: trimmed, startSec: windowStart, endSec: singleEnd }];
  }

  // Bei 4+ Sätzen benachbarte kürzeste Paare zusammenführen, bis maximal 3 ausgewogene Cues übrig sind
  const groups = [...rawSentences];
  while (groups.length > 3) {
    let bestIdx = 0;
    let bestLen = Infinity;
    for (let i = 0; i < groups.length - 1; i++) {
      const combined = groups[i].length + groups[i + 1].length;
      if (combined < bestLen) {
        bestLen = combined;
        bestIdx = i;
      }
    }
    groups.splice(bestIdx, 2, `${groups[bestIdx]} ${groups[bestIdx + 1]}`);
  }

  const windowEnd = Math.max(windowStart + 1.2, safeDuration - 0.1);
  const gapSec = 0.2;
  const totalAvailable = Math.max(0.8, windowEnd - windowStart - gapSec * (groups.length - 1));
  const totalChars = groups.reduce((acc, s) => acc + s.length, 0) || 1;

  const cues: SubtitleCue[] = [];
  let cursor = windowStart;
  for (let i = 0; i < groups.length; i++) {
    const share = groups[i].length / totalChars;
    const dur = i === groups.length - 1 ? windowEnd - cursor : totalAvailable * share;
    const startSec = Number(cursor.toFixed(2));
    const endSec = Number(Math.min(windowEnd, cursor + dur).toFixed(2));
    cues.push({ text: groups[i], startSec, endSec });
    cursor = endSec + gapSec;
  }

  return cues;
}

/**
 * Prototyp-Vorschau-Definition für Karte 04/39 ("Die Hand Gottes").
 * Wird in den Einstellungen verwendet, ohne den Spielstand/das Achievement-Profil zu verändern.
 */
export const HAND_OF_GOD_PREVIEW_REQUEST: ImmersiveRevealRequest = {
  achievementId: "ach_04",
  rarity: "rare",
  rarityLabel: "Selten",
  historicalBadge: "WM 1986 · MEXIKO",
  userInitiated: true,
  isPreview: true,
  card: {
    card_id: "card_04",
    card_number: "04/39",
    title: "Die Hand Gottes",
    subtitle: "Saison-Edition",
    artwork_path: "cards/card_04.webp",
    reveal_video_path: "cards/card_04_reveal.mp4",
    reveal_freeze_at_sec: 10.2,
    reveal_zoom_origin: [0.498, 0.378],
    flavor_text:
      "1986: Im Viertelfinale gegen England erzielt Diego Maradona ein irreguläres Tor mit der Hand. Nach dem Spiel erklärt Maradona sein erstes Tor mit „ein bisschen Maradonas Kopf und ein bisschen die Hand Gottes“.",
  },
};

export const HAND_OF_GOD_PREVIEW_TOAST: UnlockToastNotice = {
  id: HAND_OF_GOD_PREVIEW_REQUEST.achievementId,
  card: HAND_OF_GOD_PREVIEW_REQUEST.card,
  rarity: HAND_OF_GOD_PREVIEW_REQUEST.rarity,
  rarityLabel: HAND_OF_GOD_PREVIEW_REQUEST.rarityLabel,
  categoryLabel: "Saison",
  description: "Deine erste komplette Saison bis zum Saisonende durchgespielt",
  historicalBadge: HAND_OF_GOD_PREVIEW_REQUEST.historicalBadge,
  isPreview: true,
};

/**
 * Vorschau-Definition für Karte 01/39 ("Der totale Fußball", Seltenheit Gewöhnlich).
 * Reine Vorschau für Einstellungen — schaltet im Profil 0 Karten frei.
 */
export const TOTAL_FOOTBALL_PREVIEW_SHOWCASE: CardShowcaseRequest = {
  achievementId: "ach_01",
  rarity: "common",
  rarityLabel: "Gewöhnlich",
  categoryLabel: "Saison",
  description: "Du hast zum ersten Mal einen Spieltag einer neuen Saison abgeschlossen",
  isPreview: true,
  card: {
    card_id: "card_01",
    card_number: "01/39",
    title: "Der totale Fußball",
    subtitle: "Saison-Edition",
    artwork_path: "cards/card_01.webp",
    reveal_video_path: null,
    flavor_text:
      "1965‑1974: Von 1965 bis 1974 entwickelt Rinus Michels bei Ajax und danach in der Nationalmannschaft ein Spiel, in dem die Spieler die Positionen tauschen und hoch pressen. Ajax gewinnt den Europapokal der Landesmeister 1971 mit ihm, danach zweimal mit Ștefan Kovács; die Niederlande erreichen das WM‑Finale 1974.",
  },
};

export const TOTAL_FOOTBALL_PREVIEW_TOAST: UnlockToastNotice = {
  id: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.achievementId,
  card: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.card,
  rarity: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.rarity,
  rarityLabel: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.rarityLabel,
  categoryLabel: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.categoryLabel,
  description: TOTAL_FOOTBALL_PREVIEW_SHOWCASE.description ?? undefined,
  historicalBadge: "1965‑1974 · SAISON",
  isPreview: true,
};
