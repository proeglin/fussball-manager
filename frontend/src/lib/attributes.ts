import type { PlayerAttributes, Position } from "./api/types";
import { positionGroupOf } from "./positions";

export interface AttrFieldMeta {
  key: string;
  label: string;
  shortLabel?: string;
}

export interface AttrSectionMeta {
  title: string;
  fields: readonly AttrFieldMeta[];
}

export const MAIN_ATTR_FIELDS: readonly AttrFieldMeta[] = [
  { key: "pace", label: "Tempo", shortLabel: "TEM" },
  { key: "shooting", label: "Schießen", shortLabel: "SCH" },
  { key: "passing", label: "Passen", shortLabel: "PAS" },
  { key: "dribbling", label: "Dribbling", shortLabel: "DRI" },
  { key: "defending", label: "Defensive", shortLabel: "DEF" },
  { key: "physicality", label: "Physis", shortLabel: "PHY" },
] as const;

export const GK_ATTR_FIELDS: readonly AttrFieldMeta[] = [
  { key: "diving", label: "Hechten" },
  { key: "handling", label: "Ballsicherheit" },
  { key: "kicking", label: "Abschlag" },
  { key: "positioning", label: "Stellungsspiel" },
  { key: "reflexes", label: "Reflexe" },
] as const;

export const DEF_DETAIL_FIELDS: readonly AttrFieldMeta[] = [
  { key: "awareness", label: "Defensivbewusstsein" },
  { key: "standing_tackle", label: "Faire Zweikämpfe" },
  { key: "sliding_tackle", label: "Grätsche" },
] as const;

export const MID_DETAIL_FIELDS: readonly AttrFieldMeta[] = [
  { key: "skill_dribbling", label: "Dribbling" },
  { key: "curve", label: "Effet" },
  { key: "fk_accuracy", label: "Freistoßpräzision" },
  { key: "long_passing", label: "Lange Pässe" },
  { key: "ball_control", label: "Ballkontrolle" },
] as const;

export const FWD_DETAIL_FIELDS: readonly AttrFieldMeta[] = [
  { key: "crossing", label: "Flanken" },
  { key: "finishing", label: "Abschluss" },
  { key: "heading_accuracy", label: "Kopfballpräzision" },
  { key: "short_passing", label: "Kurze Pässe" },
  { key: "volleys", label: "Volleys" },
] as const;

export type AttributeKind = PlayerAttributes["kind"];

export function attributeKindForPosition(pos: Position): AttributeKind {
  switch (positionGroupOf(pos)) {
    case "TW":
      return "goalkeeper";
    case "ABW":
      return "defender";
    case "MF":
      return "midfielder";
    case "ST_GRP":
      return "forward";
  }
}

export function attributeSectionsForKind(kind: AttributeKind): AttrSectionMeta[] {
  switch (kind) {
    case "goalkeeper":
      return [{ title: "Torwartwerte", fields: GK_ATTR_FIELDS }];
    case "defender":
      return [
        { title: "Hauptwerte", fields: MAIN_ATTR_FIELDS },
        { title: "Detailwerte Defensive", fields: DEF_DETAIL_FIELDS },
      ];
    case "midfielder":
      return [
        { title: "Hauptwerte", fields: MAIN_ATTR_FIELDS },
        { title: "Detailwerte Technik", fields: MID_DETAIL_FIELDS },
      ];
    case "forward":
      return [
        { title: "Hauptwerte", fields: MAIN_ATTR_FIELDS },
        { title: "Detailwerte Angriff", fields: FWD_DETAIL_FIELDS },
      ];
  }
}

export function attributeSectionsForPosition(pos: Position): AttrSectionMeta[] {
  return attributeSectionsForKind(attributeKindForPosition(pos));
}

export function getAttrValue(attrs: PlayerAttributes, key: string): number {
  const rec = attrs as unknown as Record<string, unknown>;
  const v = rec[key];
  return typeof v === "number" ? v : 0;
}

/** NVIDIA-konforme Farbcodierung für Attributbalken (1–99). */
export function attrBarClass(val: number): string {
  if (val >= 85) return "bg-nv-primary";
  if (val >= 75) return "bg-[#bff230]";
  if (val >= 65) return "bg-nv-warning-bright";
  return "bg-nv-stone";
}

export function attrValueTextClass(val: number): string {
  if (val >= 85) return "text-nv-primary";
  if (val >= 75) return "text-[#bff230]";
  if (val >= 65) return "text-nv-warning-bright";
  return "text-nv-ash";
}

function clampAttr(v: number): number {
  return Math.max(15, Math.min(99, Math.round(v)));
}

/**
 * Berechnet die dynamische Gesamtstärke (`OVR`, 1–99) positionsgewichtet aus den Einzelattributen.
 * Identische Ganzzahl-Gewichtung (Summe = 100) wie `PlayerAttributes::compute_overall` in `sim-core`.
 */
export function computeOverallFromAttributes(
  pos: Position,
  attrs: Record<string, unknown> | PlayerAttributes,
): number | null {
  const num = (key: string): number | null => {
    const raw = (attrs as Record<string, unknown>)[key];
    if (raw === null || raw === undefined || String(raw).trim() === "") return null;
    const n = Number(raw);
    if (!Number.isInteger(n) || n < 1 || n > 99) return null;
    return n;
  };

  let weightedSum = 0;
  switch (positionGroupOf(pos)) {
    case "TW": {
      const diving = num("diving");
      const handling = num("handling");
      const kicking = num("kicking");
      const positioning = num("positioning");
      const reflexes = num("reflexes");
      if (
        diving === null ||
        handling === null ||
        kicking === null ||
        positioning === null ||
        reflexes === null
      ) {
        return null;
      }
      weightedSum =
        diving * 25 + handling * 23 + kicking * 6 + positioning * 21 + reflexes * 25;
      break;
    }
    case "ABW": {
      const pace = num("pace");
      const shooting = num("shooting");
      const passing = num("passing");
      const dribbling = num("dribbling");
      const defending = num("defending");
      const physicality = num("physicality");
      const awareness = num("awareness");
      const standing_tackle = num("standing_tackle");
      const sliding_tackle = num("sliding_tackle");
      if (
        pace === null ||
        shooting === null ||
        passing === null ||
        dribbling === null ||
        defending === null ||
        physicality === null ||
        awareness === null ||
        standing_tackle === null ||
        sliding_tackle === null
      ) {
        return null;
      }
      if (pos === "LV" || pos === "RV") {
        weightedSum =
          pace * 17 +
          shooting +
          passing * 9 +
          dribbling * 8 +
          defending * 20 +
          physicality * 6 +
          awareness * 14 +
          standing_tackle * 15 +
          sliding_tackle * 10;
      } else {
        weightedSum =
          pace * 5 +
          shooting +
          passing * 2 +
          dribbling +
          defending * 26 +
          physicality * 14 +
          awareness * 21 +
          standing_tackle * 20 +
          sliding_tackle * 10;
      }
      break;
    }
    case "MF": {
      const pace = num("pace");
      const shooting = num("shooting");
      const passing = num("passing");
      const dribbling = num("dribbling");
      const defending = num("defending");
      const physicality = num("physicality");
      const skill_dribbling = num("skill_dribbling");
      const curve = num("curve");
      const fk_accuracy = num("fk_accuracy");
      const long_passing = num("long_passing");
      const ball_control = num("ball_control");
      if (
        pace === null ||
        shooting === null ||
        passing === null ||
        dribbling === null ||
        defending === null ||
        physicality === null ||
        skill_dribbling === null ||
        curve === null ||
        fk_accuracy === null ||
        long_passing === null ||
        ball_control === null
      ) {
        return null;
      }
      if (pos === "DM") {
        weightedSum =
          pace * 7 +
          shooting * 2 +
          passing * 16 +
          dribbling * 8 +
          defending * 20 +
          physicality * 14 +
          skill_dribbling * 4 +
          curve * 2 +
          fk_accuracy * 2 +
          long_passing * 13 +
          ball_control * 12;
      } else if (pos === "LM" || pos === "RM") {
        weightedSum =
          pace * 18 +
          shooting * 9 +
          passing * 15 +
          dribbling * 17 +
          defending +
          physicality +
          skill_dribbling * 15 +
          curve * 5 +
          fk_accuracy +
          long_passing * 4 +
          ball_control * 14;
      } else {
        weightedSum =
          pace * 6 +
          shooting * 12 +
          passing * 19 +
          dribbling * 17 +
          defending +
          physicality +
          skill_dribbling * 14 +
          curve * 4 +
          fk_accuracy * 2 +
          long_passing * 8 +
          ball_control * 16;
      }
      break;
    }
    case "ST_GRP": {
      const pace = num("pace");
      const shooting = num("shooting");
      const passing = num("passing");
      const dribbling = num("dribbling");
      const defending = num("defending");
      const physicality = num("physicality");
      const crossing = num("crossing");
      const finishing = num("finishing");
      const heading_accuracy = num("heading_accuracy");
      const short_passing = num("short_passing");
      const volleys = num("volleys");
      if (
        pace === null ||
        shooting === null ||
        passing === null ||
        dribbling === null ||
        defending === null ||
        physicality === null ||
        crossing === null ||
        finishing === null ||
        heading_accuracy === null ||
        short_passing === null ||
        volleys === null
      ) {
        return null;
      }
      if (pos === "LF" || pos === "RF") {
        weightedSum =
          pace * 20 +
          shooting * 15 +
          passing * 5 +
          dribbling * 20 +
          defending +
          physicality +
          crossing * 10 +
          finishing * 16 +
          heading_accuracy +
          short_passing * 8 +
          volleys * 3;
      } else {
        weightedSum =
          pace * 11 +
          shooting * 22 +
          passing +
          dribbling * 12 +
          defending +
          physicality * 8 +
          crossing +
          finishing * 24 +
          heading_accuracy * 10 +
          short_passing * 4 +
          volleys * 6;
      }
      break;
    }
  }
  return Math.max(1, Math.min(99, Math.floor((weightedSum + 50) / 100)));
}

/** Schlägt plausible positionsabhängige Detailwerte anhand von Position und Gesamtstärke vor. */
export function suggestAttributesFromStrength(pos: Position, overall: number): PlayerAttributes {
  const ovr = Math.max(35, Math.min(99, Math.round(overall)));
  switch (positionGroupOf(pos)) {
    case "TW":
      return {
        kind: "goalkeeper",
        diving: clampAttr(ovr + 1),
        handling: clampAttr(ovr - 1),
        kicking: clampAttr(ovr - 3),
        positioning: clampAttr(ovr),
        reflexes: clampAttr(ovr + 2),
      };
    case "ABW": {
      const isWb = pos === "LV" || pos === "RV";
      return {
        kind: "defender",
        pace: clampAttr(ovr + (isWb ? 3 : -6)),
        shooting: clampAttr(ovr + (isWb ? -16 : -24)),
        passing: clampAttr(ovr + (isWb ? -4 : -11)),
        dribbling: clampAttr(ovr + (isWb ? -3 : -12)),
        defending: clampAttr(ovr + (isWb ? -2 : 2)),
        physicality: clampAttr(ovr + (isWb ? -2 : 3)),
        awareness: clampAttr(ovr + (isWb ? -2 : 2)),
        standing_tackle: clampAttr(ovr + (isWb ? -1 : 3)),
        sliding_tackle: clampAttr(ovr + (isWb ? -2 : 1)),
      };
    }
    case "MF": {
      const isDm = pos === "DM";
      const isWing = pos === "LM" || pos === "RM";
      return {
        kind: "midfielder",
        pace: clampAttr(ovr + (isWing ? 5 : isDm ? -5 : 0)),
        shooting: clampAttr(ovr + (isDm ? -11 : -4)),
        passing: clampAttr(ovr + 1),
        dribbling: clampAttr(ovr + (isDm ? -3 : 2)),
        defending: clampAttr(ovr + (isDm ? 2 : -18)),
        physicality: clampAttr(ovr + (isDm ? 2 : -8)),
        skill_dribbling: clampAttr(ovr + (isDm ? -4 : 3)),
        curve: clampAttr(ovr + (isDm ? -7 : 0)),
        fk_accuracy: clampAttr(ovr + (isDm ? -11 : -4)),
        long_passing: clampAttr(ovr + (isDm ? 1 : -1)),
        ball_control: clampAttr(ovr + 2),
      };
    }
    case "ST_GRP": {
      const isWing = pos === "LF" || pos === "RF";
      return {
        kind: "forward",
        pace: clampAttr(ovr + (isWing ? 6 : 1)),
        shooting: clampAttr(ovr + (isWing ? -2 : 2)),
        passing: clampAttr(ovr + (isWing ? -4 : -10)),
        dribbling: clampAttr(ovr + (isWing ? 4 : -1)),
        defending: clampAttr(ovr - 30),
        physicality: clampAttr(ovr + (isWing ? -10 : -2)),
        crossing: clampAttr(ovr + (isWing ? 1 : -12)),
        finishing: clampAttr(ovr + (isWing ? -1 : 3)),
        heading_accuracy: clampAttr(ovr + (isWing ? -12 : 1)),
        short_passing: clampAttr(ovr + (isWing ? -2 : -4)),
        volleys: clampAttr(ovr + (isWing ? -4 : 0)),
      };
    }
  }
}
