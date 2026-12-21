import type { AchievementCardView, CardRarity } from "./api";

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
      "1986: Im Viertelfinale gegen England erzielt Diego Maradona ein irreguläres Tor mit der Hand",
  },
};
