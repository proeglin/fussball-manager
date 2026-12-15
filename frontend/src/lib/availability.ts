import type { Player, SuspensionReason } from "./api";

export function isSuspended(p: Player): boolean {
  return (p.suspension?.matches_remaining ?? 0) > 0;
}

export function isInjured(p: Player): boolean {
  return (p.injury?.matches_remaining ?? 0) > 0;
}

export function isUnavailable(p: Player): boolean {
  return isSuspended(p) || isInjured(p);
}

export function suspensionReasonLabel(reason: SuspensionReason, leagueYellows = 0): string {
  switch (reason) {
    case "red_card":
      return "Rot";
    case "second_yellow":
      return "Gelb-Rot";
    case "yellow_accumulation":
      return leagueYellows >= 5 && leagueYellows % 5 === 0 ? `${leagueYellows}. Gelbe` : "5. Gelbe";
  }
}

export function suspensionBadgeText(p: Player): string | null {
  const s = p.suspension;
  if (!s || s.matches_remaining <= 0) return null;
  const reason = suspensionReasonLabel(s.reason, p.league_yellow_cards ?? 0);
  return `GESPERRT · ${s.matches_remaining} Sp. (${reason})`;
}

export function suspensionShortText(p: Player): string | null {
  const s = p.suspension;
  if (!s || s.matches_remaining <= 0) return null;
  return `GESPERRT · ${s.matches_remaining} Sp.`;
}

export function injuryBadgeText(p: Player): string | null {
  const inj = p.injury;
  if (!inj || inj.matches_remaining <= 0) return null;
  return `VERLETZT · ${inj.matches_remaining} Sp. (${inj.kind})`;
}

export function injuryShortText(p: Player): string | null {
  const inj = p.injury;
  if (!inj || inj.matches_remaining <= 0) return null;
  return `VERLETZT · ${inj.matches_remaining} Sp.`;
}

export function totalYellowCards(p: Player): number {
  return Math.max(p.stats?.yellow_cards ?? 0, p.league_yellow_cards ?? 0);
}

export function isYellowThreat(p: Player): boolean {
  const ly = p.league_yellow_cards ?? 0;
  return ly > 0 && ly % 5 === 4;
}

export function absenceCounts(players: Player[]): { total: number; suspended: number; injured: number } {
  let total = 0;
  let suspended = 0;
  let injured = 0;
  for (const p of players) {
    const s = isSuspended(p);
    const i = isInjured(p);
    if (s) suspended++;
    if (i) injured++;
    if (s || i) total++;
  }
  return { total, suspended, injured };
}
