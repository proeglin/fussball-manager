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

/**
 * Verhindert, dass ein darunterliegender Skeleton-/Zag-Dialog (z. B. EditorModal)
 * geschlossen wird, wenn der Nutzer auf das Sammelkarten-Popup oben rechts oder ein
 * aktives Sammelkarten-Overlay klickt (insbesondere auf breiten Monitoren außerhalb
 * der Dialog-Rechteckgrenzen).
 */
export function keepDialogOpenForCardOverlays(event: {
  preventDefault: () => void;
  detail?: { target?: EventTarget | null; originalEvent?: Event };
}): void {
  const target = event.detail?.target ?? event.detail?.originalEvent?.target ?? null;
  if (
    target instanceof Element &&
    target.closest(
      '[data-testid="achievement-toast-stack"], [data-testid="card-showcase-modal"], [data-testid="immersive-card-reveal"]',
    )
  ) {
    event.preventDefault();
  }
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

export interface CardPreviewSeed {
  achievementId: string;
  rarity: CardRarity;
  category: AchievementCategory;
  description: string;
  historicalBadge?: string;
  card: AchievementCardView;
}

export interface CardPreviewEntry {
  achievementId: string;
  rarity: CardRarity;
  rarityLabel: string;
  categoryLabel: string;
  modeLabel: string;
  card: AchievementCardView;
  toast: UnlockToastNotice;
  revealRequest: ImmersiveRevealRequest | null;
}

function createCardPreviewEntry(seed: CardPreviewSeed): CardPreviewEntry {
  const rarityLabel = rarityLabelFor(seed.rarity);
  const categoryLabel = categoryLabelFor(seed.category);
  const historicalBadge = seed.historicalBadge ?? extractHistoricalBadge(seed.card);
  const hasImmersiveReveal = Boolean(seed.card.reveal_video_path && seed.rarity !== "common");

  const toast: UnlockToastNotice = {
    id: seed.achievementId,
    card: seed.card,
    rarity: seed.rarity,
    rarityLabel,
    categoryLabel,
    description: seed.description,
    historicalBadge,
    isPreview: true,
  };

  const revealRequest: ImmersiveRevealRequest | null = hasImmersiveReveal
    ? {
        achievementId: seed.achievementId,
        card: seed.card,
        rarity: seed.rarity,
        rarityLabel,
        historicalBadge,
        userInitiated: true,
        isPreview: true,
      }
    : null;

  return {
    achievementId: seed.achievementId,
    rarity: seed.rarity,
    rarityLabel,
    categoryLabel,
    modeLabel: hasImmersiveReveal ? "Video-Reveal" : "3D-Karte",
    card: seed.card,
    toast,
    revealRequest,
  };
}

/**
 * Datengetriebene Vorschau-Definitionen für alle fertig eingebundenen Sammelkarten.
 * Reine Vorschau für Einstellungen — schaltet im Profil strikt 0 Karten frei.
 * Künftige Karten (05/39 bis 39/39) können hier direkt als Eintrag ergänzt werden.
 */
const CARD_PREVIEW_SEEDS: CardPreviewSeed[] = [
  {
    achievementId: "ach_01",
    rarity: "common",
    category: "season",
    description: "Du hast zum ersten Mal einen Spieltag einer neuen Saison abgeschlossen",
    historicalBadge: "1965‑1974 · SAISON",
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
  },
  {
    achievementId: "ach_02",
    rarity: "common",
    category: "season",
    description: "Vor einem Spiel die Taktik / Startelf manuell angepasst und gespeichert",
    historicalBadge: "1989‑1996 · SAISON",
    card: {
      card_id: "card_02",
      card_number: "02/39",
      title: "Das italienische 3‑5‑2",
      subtitle: "Saison-Edition",
      artwork_path: "cards/card_02.webp",
      reveal_video_path: null,
      flavor_text:
        "1989‑1996: Ein Libero, zwei Manndecker, zwei Außenspieler, die die ganze Seitenlinie beackern: Mit diesem System führt Nevio Scala den AC Parma 1990 in die Serie A und danach in vier Spielzeiten zu einem italienischen Pokal und drei Europapokalen.",
    },
  },
  {
    achievementId: "ach_03",
    rarity: "common",
    category: "season",
    description: "Eine komplette Hinrunde (Hälfte aller Spieltage einer Saison) abgeschlossen",
    historicalBadge: "1982 · SAISON",
    card: {
      card_id: "card_03",
      card_number: "03/39",
      title: "Schande von Gijón",
      subtitle: "Saison-Edition",
      artwork_path: "cards/card_03.webp",
      reveal_video_path: null,
      flavor_text:
        "1982: Am 25. Juni in Gijón schlägt Deutschland Österreich durch ein Tor von Horst Hrubesch 1‑0, danach stellen beide Mannschaften das Spielen ein: Das Ergebnis bringt beide weiter und wirft Algerien raus, die FIFA ändert daraufhin ihre Regeln.",
    },
  },
  {
    achievementId: "ach_04",
    rarity: "rare",
    category: "season",
    description: "Deine erste komplette Saison bis zum Saisonende durchgespielt",
    historicalBadge: "WM 1986 · MEXIKO",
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
  },
  {
    achievementId: "ach_07",
    rarity: "common",
    category: "matchday",
    description: "Du hast dein erstes Spiel selbst simuliert",
    historicalBadge: "1994 · SPIELTAG",
    card: {
      card_id: "card_07",
      card_number: "07/39",
      title: "Das Drama von Pasadena",
      subtitle: "Spieltag-Edition",
      artwork_path: "cards/card_07.webp",
      reveal_video_path: null,
      flavor_text:
        "1994: Erstmals wird ein WM-Finale im Elfmeterschießen entschieden: Brasilien schlägt Italien, nachdem Superstar Roberto Baggio den entscheidenden Strafstoß über das Tor schießt.",
    },
  },
  {
    achievementId: "ach_08",
    rarity: "common",
    category: "matchday",
    description: "Du hast 5 Spiele selbst simuliert",
    historicalBadge: "1954 · SPIELTAG",
    card: {
      card_id: "card_08",
      card_number: "08/39",
      title: "Das Wunder von Bern",
      subtitle: "Spieltag-Edition",
      artwork_path: "cards/card_08.webp",
      reveal_video_path: null,
      flavor_text:
        "1954: Am 4. Juli 1954 im Berner Wankdorfstadion schlägt Deutschland unter Sepp Herberger, nach acht Minuten 0‑2 im Rückstand, das seit vier Jahren ungeschlagene Ungarn von Puskás 3‑2 und gewinnt seine erste Weltmeisterschaft.",
    },
  },
  {
    achievementId: "ach_09",
    rarity: "common",
    category: "matchday",
    description: "Du hast 10 Spiele selbst simuliert",
    historicalBadge: "2008‑2012 · SPIELTAG",
    card: {
      card_id: "card_09",
      card_number: "09/39",
      title: "Tiki‑Taka",
      subtitle: "Spieltag-Edition",
      artwork_path: "cards/card_09.webp",
      reveal_video_path: null,
      flavor_text:
        "2008‑2012: Kurzpässe, ein oder zwei Kontakte, Geduld bis zur Lücke: Von 2008 bis 2012 gewinnt Guardiolas Barça 14 von 19 Titeln, und Spanien holt mit diesem Spiel nacheinander die EM 2008, die WM 2010 und die EM 2012.",
    },
  },
  {
    achievementId: "ach_13",
    rarity: "common",
    category: "transfer_market",
    description: "Deinen ersten Spielertransfer auf dem Transfermarkt abgeschlossen",
    historicalBadge: "2001 · TRANSFERMARKT",
    card: {
      card_id: "card_13",
      card_number: "13/39",
      title: "Der 4-Minuten-Meister",
      subtitle: "Transfermarkt-Edition",
      artwork_path: "cards/card_13.webp",
      reveal_video_path: null,
      flavor_text:
        "2001: Am letzten Spieltag wähnt sich der FC Schalke 04 nach einem 5:3 gegen Unterhaching bereits als Meister, bis Patrik Andersson in der 94. Minute per indirektem Freistoß den späten Ausgleich für den FC Bayern in Hamburg erzielt und die Schale nach München holt.",
    },
  },
  {
    achievementId: "ach_14",
    rarity: "common",
    category: "transfer_market",
    description: "5 Spielertransfers abgeschlossen",
    historicalBadge: "1970 · TRANSFERMARKT",
    card: {
      card_id: "card_14",
      card_number: "14/39",
      title: "Gelbe und Rote Karten",
      subtitle: "Transfermarkt-Edition",
      artwork_path: "cards/card_14.webp",
      reveal_video_path: null,
      flavor_text:
        "1970: Erdacht vom englischen Schiedsrichter Ken Aston nach dem WM‑Viertelfinale England gegen Argentinien 1966, werden die Gelbe und die Rote Karte bei den Olympischen Spielen 1968 getestet und bei der Weltmeisterschaft 1970 eingesetzt, bei der kein Spieler vom Platz fliegt.",
    },
  },
  {
    achievementId: "ach_18",
    rarity: "common",
    category: "statistics",
    description: "Das Statistik-Center zum ersten Mal geöffnet",
    historicalBadge: "1996 · STATISTIKEN",
    card: {
      card_id: "card_18",
      card_number: "18/39",
      title: "Das erste Golden Goal",
      subtitle: "Statistik-Edition",
      artwork_path: "cards/card_18.webp",
      reveal_video_path: null,
      flavor_text:
        "1996: Oliver Bierhoff erzielt im Finale gegen Tschechien in der Verlängerung das erste „Golden Goal“ der Fußballgeschichte und beendet das Spiel sofort zum 2:1-Titelgewinn für Deutschland.",
    },
  },
  {
    achievementId: "ach_19",
    rarity: "common",
    category: "statistics",
    description:
      "Alle Bereiche im Statistik-Center (Torschützen, Vorlagen, Fairplay, Teams & Chronik) angesehen",
    historicalBadge: "1989 · STATISTIKEN",
    card: {
      card_id: "card_19",
      card_number: "19/39",
      title: "Hillsborough‑Katastrophe",
      subtitle: "Statistik-Edition",
      artwork_path: "cards/card_19.webp",
      reveal_video_path: null,
      flavor_text:
        "1989: Am 15. April, im FA‑Cup‑Halbfinale zwischen Liverpool und Nottingham Forest in Sheffield, strömen nach der Öffnung von Tor C Fans in die bereits vollen mittleren Pferche der Leppings‑Lane‑Tribüne: 97 Tote, 766 Verletzte.",
    },
  },
  {
    achievementId: "ach_23",
    rarity: "common",
    category: "tournaments",
    description: "Den Bereich „Historische Turniere“ zum ersten Mal geöffnet",
    historicalBadge: "1976 · TURNIERE",
    card: {
      card_id: "card_23",
      card_number: "23/39",
      title: "Panenkas Lupfer",
      subtitle: "Turnier-Edition",
      artwork_path: "cards/card_23.webp",
      reveal_video_path: null,
      flavor_text:
        "1976: Im Finale gegen Deutschland entscheidet Antonín Panenka das erste Elfmeterschießen eines großen Turniers mit einem frechen Lupfer in die Tormitte für die Tschechoslowakei.",
    },
  },
  {
    achievementId: "ach_24",
    rarity: "common",
    category: "tournaments",
    description: "Einen historischen Nationalteam-Kader im Turnier-Archiv geöffnet",
    historicalBadge: "1979 · TURNIERE",
    card: {
      card_id: "card_24",
      card_number: "24/39",
      title: "Eine Million Pfund",
      subtitle: "Turnier-Edition",
      artwork_path: "cards/card_24.webp",
      reveal_video_path: null,
      flavor_text:
        "1979: Am 9. Februar kauft Nottingham Forest Trevor Francis für rund 1,15 Millionen Pfund von Birmingham City, der erste Millionentransfer im britischen Fußball; am 30. Mai bringt sein Kopfballtor Forest den Europapokal der Landesmeister.",
    },
  },
  {
    achievementId: "ach_25",
    rarity: "common",
    category: "tournaments",
    description: "Dein erstes historisches Turnier (WM oder EM) komplett gespielt und abgeschlossen",
    historicalBadge: "1966 · TURNIERE",
    card: {
      card_id: "card_25",
      card_number: "25/39",
      title: "Wembley-Tor",
      subtitle: "Turnier-Edition",
      artwork_path: "cards/card_25.webp",
      reveal_video_path: null,
      flavor_text:
        "1966: Am 30. Juli in Wembley schlägt England Deutschland nach Verlängerung 4‑2 und gewinnt seine einzige Weltmeisterschaft, dank eines Dreierpacks von Geoff Hurst, dessen zweites Tor, vom Linienrichter Tofiq Bahramov gegeben, bis heute umstritten ist.",
    },
  },
  {
    achievementId: "ach_29",
    rarity: "common",
    category: "editor",
    description: "Den Datenbank-Editor zum ersten Mal geöffnet",
    historicalBadge: "2016 · EDITOR",
    card: {
      card_id: "card_29",
      card_number: "29/39",
      title: "Islands „Huh“-Sensation",
      subtitle: "Editor-Edition",
      artwork_path: "cards/card_29.webp",
      reveal_video_path: null,
      flavor_text:
        "2016: EM-Debütant Island (rund 330.000 Einwohner) wirft England im Achtelfinale aus dem Turnier und begeistert mit dem Fangesang der Fans weltweit.",
    },
  },
  {
    achievementId: "ach_30",
    rarity: "common",
    category: "editor",
    description: "Einen Spieler im Editor bearbeitet und gespeichert",
    historicalBadge: "2012 · EDITOR",
    card: {
      card_id: "card_30",
      card_number: "30/39",
      title: "91 Tore in einem Kalenderjahr",
      subtitle: "Editor-Edition",
      artwork_path: "cards/card_30.webp",
      reveal_video_path: null,
      flavor_text:
        "2012: Am 22. Dezember in Valladolid erzielt Lionel Messi sein 91. Tor des Kalenderjahres, 79 für den FC Barcelona und 12 für Argentinien.",
    },
  },
  {
    achievementId: "ach_34",
    rarity: "common",
    category: "secret",
    description:
      "Ein Spiel mit eigener Aufstellung selbst angepfiffen, mind. 1 Tor eingetragen und gewonnen",
    historicalBadge: "1988‑1996 · GEHEIMNIS",
    card: {
      card_id: "card_34",
      card_number: "34/39",
      title: "Cruyffs Dream Team",
      subtitle: "Geheimnis-Edition",
      artwork_path: "cards/card_34.webp",
      reveal_video_path: null,
      flavor_text:
        "1988‑1996: Ein aufbauender Libero, eine Raute im Mittelfeld, Flügelspieler an der Seitenlinie: Mit diesem 3‑4‑3 holt Johan Cruyff 1992 in Wembley den ersten Europapokal der Landesmeister für den FC Barcelona und gewinnt von 1991 bis 1994 viermal in Folge La Liga.",
    },
  },
];

export const CARD_PREVIEW_ENTRIES: CardPreviewEntry[] = CARD_PREVIEW_SEEDS.map(createCardPreviewEntry);

export const HAND_OF_GOD_PREVIEW_REQUEST: ImmersiveRevealRequest =
  CARD_PREVIEW_ENTRIES.find((e) => e.achievementId === "ach_04")!.revealRequest!;

export const HAND_OF_GOD_PREVIEW_TOAST: UnlockToastNotice =
  CARD_PREVIEW_ENTRIES.find((e) => e.achievementId === "ach_04")!.toast;

export const TOTAL_FOOTBALL_PREVIEW_TOAST: UnlockToastNotice =
  CARD_PREVIEW_ENTRIES.find((e) => e.achievementId === "ach_01")!.toast;
