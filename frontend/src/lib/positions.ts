import type { Position, PositionGroupFilter } from "./api/types";

export const ALL_POSITIONS: readonly Position[] = [
  "TW",
  "IV",
  "LV",
  "RV",
  "DM",
  "OM",
  "LM",
  "RM",
  "ST",
  "LF",
  "RF",
] as const;

export const POSITION_LABELS: Record<Position, string> = {
  TW: "Torwart",
  IV: "Innenverteidiger",
  LV: "Linker Verteidiger",
  RV: "Rechter Verteidiger",
  DM: "Defensives Mittelfeld",
  OM: "Offensives Mittelfeld",
  LM: "Linkes Mittelfeld",
  RM: "Rechtes Mittelfeld",
  ST: "Stürmer",
  LF: "Linker Flügelstürmer",
  RF: "Rechter Flügelstürmer",
};

export interface PositionGroupMeta {
  id: PositionGroupFilter;
  shortLabel: string;
  label: string;
  positions: readonly Position[];
}

export const POSITION_GROUPS: readonly PositionGroupMeta[] = [
  { id: "TW", shortLabel: "TW", label: "Torwart", positions: ["TW"] },
  { id: "ABW", shortLabel: "ABW", label: "Verteidigung", positions: ["IV", "LV", "RV"] },
  { id: "MF", shortLabel: "MF", label: "Mittelfeld", positions: ["DM", "OM", "LM", "RM"] },
  { id: "ST_GRP", shortLabel: "ST", label: "Sturm", positions: ["ST", "LF", "RF"] },
] as const;

export function positionLabel(pos: Position): string {
  return POSITION_LABELS[pos] ?? pos;
}

export function positionGroupOf(pos: Position): PositionGroupFilter {
  switch (pos) {
    case "TW":
      return "TW";
    case "IV":
    case "LV":
    case "RV":
      return "ABW";
    case "DM":
    case "OM":
    case "LM":
    case "RM":
      return "MF";
    case "ST":
    case "LF":
    case "RF":
      return "ST_GRP";
  }
}

export function positionMatchesFilter(
  pos: Position,
  filter: "ALL" | PositionGroupFilter | Position,
): boolean {
  if (filter === "ALL") return true;
  if (filter === "TW" || filter === "ABW" || filter === "MF" || filter === "ST_GRP") {
    return positionGroupOf(pos) === filter;
  }
  return pos === filter;
}

/** Dezente, NVIDIA-konforme Farbakzentuierung je Mannschaftsteil (hoher Kontrast auf #1a1a1a/#111111). */
export function positionBadgeClass(pos: Position): string {
  switch (positionGroupOf(pos)) {
    case "TW":
      return "border border-nv-warning-bright/50 bg-nv-warning-bright/12 text-nv-warning-bright";
    case "ABW":
      return "border border-[#4a8fe7]/45 bg-[#4a8fe7]/12 text-[#8fc0ff]";
    case "MF":
      return "border border-nv-primary/50 bg-nv-primary/14 text-nv-primary";
    case "ST_GRP":
      return "border border-nv-error/55 bg-nv-error/15 text-[#ff8a8a]";
  }
}
