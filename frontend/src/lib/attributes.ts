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
