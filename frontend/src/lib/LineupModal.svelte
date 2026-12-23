<script lang="ts">
  import Logo from "./Logo.svelte";
  import NationLogo from "./NationLogo.svelte";
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import {
    api,
    type Formation,
    type FormationSlotView,
    type LineupRatings,
    type MatchLineupOptions,
    type Player,
    type Position,
    type PositionFit,
    type PositionGroupFilter,
    type SideLineupOptions,
  } from "./api";
  import { POSITION_GROUPS, positionBadgeClass, positionGroupOf } from "./positions";
  import { injuryShortText, isUnavailable, suspensionShortText } from "./availability";

  let {
    matchId,
    initialSide = "home",
    tournamentMode = false,
    homeCode = "",
    awayCode = "",
    onclose,
    onsaved,
  }: {
    matchId: number;
    initialSide?: "home" | "away";
    tournamentMode?: boolean;
    homeCode?: string;
    awayCode?: string;
    onclose: () => void;
    onsaved?: (options: MatchLineupOptions) => void | Promise<void>;
  } = $props();

  const FORMATIONS: readonly Formation[] = ["4-3-3", "4-4-2", "4-2-3-1"];

  type SideDraft = { formation: Formation; starterIds: number[]; dirty: boolean };

  let options = $state<MatchLineupOptions | null>(null);
  let activeSide = $state<"home" | "away">("home");
  let drafts = $state<{ home: SideDraft; away: SideDraft }>({
    home: { formation: "4-3-3", starterIds: [], dirty: false },
    away: { formation: "4-3-3", starterIds: [], dirty: false },
  });
  let loading = $state(true);
  let saving = $state(false);
  let error = $state("");
  let feedback = $state("");

  function initDraftsFromOptions(res: MatchLineupOptions) {
    drafts = {
      home: {
        formation: res.home.formation,
        starterIds: [...res.home.starter_ids],
        dirty: false,
      },
      away: {
        formation: res.away.formation,
        starterIds: [...res.away.starter_ids],
        dirty: false,
      },
    };
    error = "";
    feedback = "";
  }

  $effect(() => {
    const id = matchId;
    const startSide = initialSide;
    const isTourney = tournamentMode;
    activeSide = startSide;
    loading = true;
    error = "";
    feedback = "";
    const req = isTourney ? api.tournamentMatchLineupOptions(id) : api.matchLineupOptions(id);
    req
      .then((res) => {
        options = res;
        initDraftsFromOptions(res);
      })
      .catch((e) => (error = String(e)))
      .finally(() => (loading = false));
  });

  const draftFormation = $derived<Formation>(drafts[activeSide].formation);
  const draftStarters = $derived<number[]>(drafts[activeSide].starterIds);

  const sideOpt = $derived<SideLineupOptions | null>(
    options ? (activeSide === "home" ? options.home : options.away) : null,
  );

  const playerMap = $derived.by(() => {
    const map = new Map<number, Player>();
    for (const p of sideOpt?.players ?? []) map.set(p.id, p);
    return map;
  });

  const slots = $derived<FormationSlotView[]>(
    sideOpt?.formation_slots[draftFormation] ?? sideOpt?.slots ?? [],
  );

  const starterSet = $derived(new Set(draftStarters));

  const benchPlayers = $derived.by<Player[]>(() => {
    const all = sideOpt?.players ?? [];
    return all
      .filter((p) => !starterSet.has(p.id))
      .sort((a, b) => Number(isUnavailable(a)) - Number(isUnavailable(b)) || b.overall - a.overall || a.id - b.id);
  });

  const availableBenchCount = $derived(benchPlayers.filter((p) => !isUnavailable(p)).length);
  const unavailableCount = $derived((sideOpt?.players ?? []).filter(isUnavailable).length);

  function computeFit(pos: Position, slot: FormationSlotView): { factor: number; fit: PositionFit } {
    if (slot.preferred.includes(pos)) return { factor: 1.0, fit: "natural" };
    if (slot.group === "TW" || pos === "TW") return { factor: 0.65, fit: "out_of_position" };
    if (slot.secondary.includes(pos) || positionGroupOf(pos) === slot.group) {
      return { factor: 0.94, fit: "related" };
    }
    return { factor: 0.85, fit: "out_of_position" };
  }

  function effectiveRatingForGroup(p: Player, group: PositionGroupFilter): number {
    const ovr = p.overall;
    const attr = p.attributes;
    if (!attr) return ovr;
    if (group === "TW" && attr.kind === "goalkeeper") {
      const d =
        0.22 * attr.diving +
        0.18 * attr.handling +
        0.12 * attr.kicking +
        0.24 * attr.positioning +
        0.24 * attr.reflexes;
      return 0.55 * ovr + 0.45 * d;
    }
    if (group === "ABW" && attr.kind === "defender") {
      const d =
        0.28 * attr.defending +
        0.18 * attr.physicality +
        0.22 * attr.awareness +
        0.18 * attr.standing_tackle +
        0.14 * attr.sliding_tackle;
      return 0.6 * ovr + 0.4 * d;
    }
    if (group === "MF" && attr.kind === "midfielder") {
      const d =
        0.24 * attr.passing +
        0.18 * attr.dribbling +
        0.16 * attr.skill_dribbling +
        0.16 * attr.long_passing +
        0.16 * attr.ball_control +
        0.06 * attr.curve +
        0.04 * attr.fk_accuracy;
      return 0.6 * ovr + 0.4 * d;
    }
    if (group === "ST_GRP" && attr.kind === "forward") {
      const d =
        0.24 * attr.shooting +
        0.14 * attr.pace +
        0.26 * attr.finishing +
        0.12 * attr.heading_accuracy +
        0.12 * attr.volleys +
        0.12 * attr.crossing;
      return 0.6 * ovr + 0.4 * d;
    }
    return ovr;
  }

  const liveRatings = $derived.by<LineupRatings>(() => {
    const buckets: Record<PositionGroupFilter, number[]> = { TW: [], ABW: [], MF: [], ST_GRP: [] };
    for (let i = 0; i < draftStarters.length; i++) {
      const p = playerMap.get(draftStarters[i]);
      const slot = slots[i];
      if (!p || !slot) continue;
      const { factor } = computeFit(p.position, slot);
      buckets[slot.group].push(effectiveRatingForGroup(p, slot.group) * factor);
    }
    const mean = (arr: number[]) => (arr.length ? arr.reduce((a, b) => a + b, 0) / arr.length : 35);
    const shortfall = draftStarters.length < 11 ? Math.max(0.55, draftStarters.length / 11) : 1;
    const defMod = draftFormation === "4-3-3" ? 0.99 : 1.0;
    const midMod = draftFormation === "4-2-3-1" ? 1.015 : 1.0;
    const attMod = draftFormation === "4-3-3" ? 1.015 : 1.0;
    const clamp = (v: number) => Math.round(Math.min(99, Math.max(30, v)) * 10) / 10;
    const gk = clamp(mean(buckets.TW) * shortfall);
    const def = clamp(mean(buckets.ABW) * defMod * shortfall);
    const mid = clamp(mean(buckets.MF) * midMod * shortfall);
    const att = clamp(mean(buckets.ST_GRP) * attMod * shortfall);
    const overall = Math.round((0.12 * gk + 0.3 * def + 0.3 * mid + 0.28 * att) * 10) / 10;
    return { gk, def, mid, att, overall };
  });

  const outOfPositionCount = $derived.by(() => {
    let count = 0;
    for (let i = 0; i < draftStarters.length; i++) {
      const p = playerMap.get(draftStarters[i]);
      const slot = slots[i];
      if (!p || !slot) continue;
      if (computeFit(p.position, slot).fit !== "natural") count++;
    }
    return count;
  });

  function switchSide(next: "home" | "away") {
    if (!options || activeSide === next) return;
    activeSide = next;
    error = "";
    feedback = "";
  }

  function selectFormation(f: Formation) {
    if (!sideOpt) return;
    const suggested = sideOpt.suggestions[f];
    drafts = {
      ...drafts,
      [activeSide]: {
        formation: f,
        starterIds: suggested && suggested.length > 0 ? [...suggested] : [...draftStarters],
        dirty: true,
      },
    };
    error = "";
    feedback = "";
  }

  function applyBestXi() {
    if (!sideOpt) return;
    const suggested = sideOpt.suggestions[draftFormation];
    if (suggested && suggested.length > 0) {
      drafts = {
        ...drafts,
        [activeSide]: {
          formation: draftFormation,
          starterIds: [...suggested],
          dirty: true,
        },
      };
      error = "";
      feedback = "Stärkste verfügbare Elf für " + draftFormation + " vorgeschlagen.";
    }
  }

  function swapSlot(slotIndex: number, newPlayerId: number) {
    if (Number.isNaN(newPlayerId)) return;
    const next = [...draftStarters];
    const existingIdx = next.indexOf(newPlayerId);
    if (existingIdx === slotIndex) return;
    if (existingIdx >= 0) {
      // Spieler innerhalb der Startelf tauschen
      const prev = next[slotIndex];
      next[slotIndex] = newPlayerId;
      next[existingIdx] = prev;
    } else {
      next[slotIndex] = newPlayerId;
    }
    drafts = {
      ...drafts,
      [activeSide]: {
        formation: draftFormation,
        starterIds: next,
        dirty: true,
      },
    };
    error = "";
    feedback = "";
  }

  const canApplyLineups = $derived(
    Boolean(
      options &&
        options.status !== "played" &&
        drafts.home.starterIds.length === 11 &&
        drafts.away.starterIds.length === 11,
    ),
  );

  async function saveLineup() {
    if (!options || !sideOpt || saving) return;
    saving = true;
    error = "";
    feedback = "";
    try {
      const sidesToSave: ("home" | "away")[] = [];
      if (drafts.home.dirty || drafts.away.dirty) {
        if (drafts.home.dirty) sidesToSave.push("home");
        if (drafts.away.dirty) sidesToSave.push("away");
      } else {
        sidesToSave.push("home", "away");
      }
      let updated: MatchLineupOptions = options;
      for (const side of sidesToSave) {
        const d = drafts[side];
        updated = tournamentMode
          ? await api.tournamentSetLineup(matchId, side, d.formation, d.starterIds)
          : await api.setMatchLineup(matchId, side, d.formation, d.starterIds);
      }
      options = updated;
      await onsaved?.(updated);
      onclose();
    } catch (e) {
      error = String(e);
      saving = false;
    }
  }

  async function resetLineup() {
    if (!options || !sideOpt) return;
    saving = true;
    error = "";
    feedback = "";
    try {
      const updated = tournamentMode
        ? await api.tournamentClearLineup(matchId, activeSide)
        : await api.clearMatchLineup(matchId, activeSide);
      options = updated;
      const freshSide = activeSide === "home" ? updated.home : updated.away;
      drafts = {
        ...drafts,
        [activeSide]: {
          formation: freshSide.formation,
          starterIds: [...freshSide.starter_ids],
          dirty: false,
        },
      };
      feedback = `Aufstellung für ${sideOpt.club_name} auf Automatik zurückgesetzt.`;
      await onsaved?.(updated);
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  function formationTraitText(f: Formation): string {
    if (f === "4-3-3") return "Offensiv (+1,5 % ST · −1,0 % ABW)";
    if (f === "4-2-3-1") return "Kompaktes Zentrum (+1,5 % MF)";
    return "Ausgewogener Klassiker";
  }

  function benchOptionLabel(p: Player): string {
    const tag = suspensionShortText(p) ?? injuryShortText(p);
    return tag
      ? `${p.name} (${p.position} · ${p.overall}) — ${tag}`
      : `${p.name} (${p.position} · ${p.overall})`;
  }
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-[60] bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-[61] flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-[94dvh] w-full max-w-4xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="lineup-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="border-b border-white/15 bg-[#111111] p-4 md:px-5">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <Dialog.Title class="text-base font-bold uppercase tracking-wider text-nv-primary md:text-lg">
                Startaufstellung &amp; Taktik
              </Dialog.Title>
              <Dialog.Description class="mt-0.5 text-xs text-nv-ash">
                Formation und Startelf für beide Teams anpassen und mit „Aufstellungen übernehmen“ direkt bestätigen.
              </Dialog.Description>
            </div>
          </div>

          {#if options}
            <div class="mt-3.5 grid grid-cols-2 gap-2">
              <button
                type="button"
                class="touch flex items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {activeSide === 'home'
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-black text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => switchSide("home")}>
                {#if tournamentMode && homeCode}
                  <NationLogo code={homeCode} name={options.home.club_name} size={20} />
                {:else}
                  <Logo name={options.home.club_name} size={20} />
                {/if}
                <span class="truncate">{options.home.club_name}</span>
                {#if options.home.is_custom || drafts.home.dirty}
                  <span
                    class="inline-block size-2 shrink-0 {activeSide === 'home' ? 'bg-black' : 'bg-nv-primary'}"
                    title="Eigene Aufstellung aktiv"></span>
                {/if}
              </button>
              <button
                type="button"
                class="touch flex items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {activeSide === 'away'
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-black text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => switchSide("away")}>
                {#if tournamentMode && awayCode}
                  <NationLogo code={awayCode} name={options.away.club_name} size={20} />
                {:else}
                  <Logo name={options.away.club_name} size={20} />
                {/if}
                <span class="truncate">{options.away.club_name}</span>
                {#if options.away.is_custom || drafts.away.dirty}
                  <span
                    class="inline-block size-2 shrink-0 {activeSide === 'away' ? 'bg-black' : 'bg-nv-primary'}"
                    title="Eigene Aufstellung aktiv"></span>
                {/if}
              </button>
            </div>
          {/if}
        </header>

        <div class="scroll-y flex-1 space-y-4 p-4 md:p-5">
          {#if loading}
            <p class="text-sm text-nv-ash">Lade Aufstellungsdaten …</p>
          {:else if sideOpt}
            {#if error}
              <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-3 text-sm font-bold text-nv-on-dark">
                {error}
              </p>
            {/if}
            {#if feedback}
              <p class="rounded-[2px] border border-nv-primary bg-nv-primary/15 p-3 text-sm font-bold text-nv-on-dark">
                {feedback}
              </p>
            {/if}

            <!-- Formations-Auswahl & Beste Elf -->
            <div class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-3.5">
              <div class="space-y-1.5">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="text-xs font-bold uppercase tracking-wider text-nv-ash">Formation</span>
                  <span class="text-xs text-nv-ash">· {formationTraitText(draftFormation)}</span>
                </div>
                <div class="flex flex-wrap gap-2">
                  {#each FORMATIONS as f}
                    <button
                      type="button"
                      class="touch nv-num rounded-[2px] border px-4 text-sm font-bold transition-colors {draftFormation === f
                        ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                        : 'border-white/15 bg-[#1a1a1a] text-nv-on-dark hover:border-nv-hairline-strong'}"
                      aria-pressed={draftFormation === f}
                      onclick={() => selectFormation(f)}>
                      {f}
                    </button>
                  {/each}
                </div>
              </div>
              <button
                type="button"
                class="nv-btn-outline text-sm"
                onclick={applyBestXi}>
                Beste Elf
              </button>
            </div>

            <!-- Live-Teamratings-Leiste -->
            <div class="grid grid-cols-5 gap-2" aria-label="Live-Teamratings">
              <div class="nv-subpanel p-2.5 text-center">
                <span class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">TW</span>
                <span class="nv-num mt-0.5 block text-lg font-bold text-nv-warning-bright md:text-xl">
                  {liveRatings.gk.toFixed(1)}
                </span>
              </div>
              <div class="nv-subpanel p-2.5 text-center">
                <span class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">ABW</span>
                <span class="nv-num mt-0.5 block text-lg font-bold text-[#8fc0ff] md:text-xl">
                  {liveRatings.def.toFixed(1)}
                </span>
              </div>
              <div class="nv-subpanel p-2.5 text-center">
                <span class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">MF</span>
                <span class="nv-num mt-0.5 block text-lg font-bold text-nv-primary md:text-xl">
                  {liveRatings.mid.toFixed(1)}
                </span>
              </div>
              <div class="nv-subpanel p-2.5 text-center">
                <span class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">ST</span>
                <span class="nv-num mt-0.5 block text-lg font-bold text-[#ff8a8a] md:text-xl">
                  {liveRatings.att.toFixed(1)}
                </span>
              </div>
              <div class="rounded-[2px] border border-nv-primary/60 bg-nv-primary/12 p-2.5 text-center">
                <span class="block text-[11px] font-bold uppercase tracking-wider text-nv-primary">Gesamt</span>
                <span class="nv-num mt-0.5 block text-lg font-bold text-nv-on-dark md:text-xl">
                  {liveRatings.overall.toFixed(1)}
                </span>
              </div>
            </div>

            <!-- Statuszeile -->
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-nv-ash">
              <div class="flex flex-wrap items-center gap-2">
                <span class="nv-badge border border-white/15 bg-[#111111] text-nv-on-dark">
                  {sideOpt.is_custom ? "Eigene Aufstellung gespeichert" : "Automatik (Vorschlag)"}
                </span>
                <span>{availableBenchCount} Bankspieler verfügbar</span>
                {#if unavailableCount > 0}
                  <span class="text-nv-warning-bright">· {unavailableCount} gesperrt/verletzt</span>
                {/if}
              </div>
              {#if outOfPositionCount > 0}
                <span class="nv-badge border border-nv-warning-bright/50 bg-nv-warning-bright/12 text-nv-warning-bright">
                  {outOfPositionCount}× Fremd-/Nebenposition
                </span>
              {:else}
                <span class="nv-badge border border-nv-primary/40 bg-nv-primary/10 text-nv-primary">
                  Alle 11 auf Hauptposition
                </span>
              {/if}
            </div>

            <!-- 11 taktische Slots gruppiert nach Mannschaftsteil -->
            <div class="space-y-4">
              {#each POSITION_GROUPS as grp (grp.id)}
                {@const grpSlots = slots.filter((s) => s.group === grp.id)}
                {#if grpSlots.length > 0}
                  <section>
                    <h3 class="mb-2 flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-nv-ash">
                      {grp.label}
                      <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">{grpSlots.length}</span>
                    </h3>
                    <div class="space-y-1.5">
                      {#each grpSlots as slot (slot.index)}
                        {@const pid = draftStarters[slot.index]}
                        {@const player = playerMap.get(pid)}
                        {@const fitInfo = player ? computeFit(player.position, slot) : null}
                        <div
                          class="nv-subpanel flex flex-wrap items-center gap-2.5 px-3 py-2 md:flex-nowrap">
                          <span
                            class="nv-badge nv-num w-14 shrink-0 border border-white/20 bg-black text-nv-on-dark">
                            {slot.label}
                          </span>

                          {#if player}
                            <div class="flex min-w-0 flex-1 items-center gap-2">
                              <PlayerAvatar
                                apiId={tournamentMode ? null : player.api_id}
                                imageKey={tournamentMode ? player.api_id : null}
                                name={player.name}
                                size={24} />
                              <span class="truncate text-sm font-bold text-nv-on-dark">{player.name}</span>
                              <span class="nv-badge shrink-0 {positionBadgeClass(player.position)}">
                                {player.position}
                              </span>
                              <span
                                class="nv-badge nv-num shrink-0 border border-white/15 bg-black text-nv-primary"
                                title="Gesamtstärke">
                                {player.overall}
                              </span>
                              {#if fitInfo && fitInfo.fit === "out_of_position"}
                                <span
                                  class="nv-badge shrink-0 border border-nv-error/60 bg-nv-error/15 text-[11px] text-[#ff8a8a]"
                                  title="Fremdposition (−{Math.round((1 - fitInfo.factor) * 100)} %)">
                                  Fremdposition
                                </span>
                              {:else if fitInfo && fitInfo.fit === "related"}
                                <span
                                  class="nv-badge shrink-0 border border-nv-warning-bright/50 bg-nv-warning-bright/12 text-[11px] text-nv-warning-bright"
                                  title="Verwandte Position (−6 %)">
                                  Nebenpos.
                                </span>
                              {/if}
                            </div>
                          {:else}
                            <span class="flex-1 text-sm text-nv-ash">Kein Spieler gewählt</span>
                          {/if}

                          <select
                            class="nv-field w-full pr-8 text-xs md:w-64 md:shrink-0"
                            aria-label="Spieler für Slot {slot.label} wählen"
                            value={pid}
                            onchange={(e) => swapSlot(slot.index, Number((e.currentTarget as HTMLSelectElement).value))}>
                            {#if player}
                              <option value={player.id}>
                                {player.name} ({player.position} · {player.overall})
                              </option>
                            {/if}
                            <optgroup label="Bank (verfügbar)">
                              {#each benchPlayers.filter((p) => !isUnavailable(p)) as bp (bp.id)}
                                <option value={bp.id}>{benchOptionLabel(bp)}</option>
                              {/each}
                            </optgroup>
                            <optgroup label="Startelf tauschen">
                              {#each draftStarters as otherId, otherIdx (otherId)}
                                {#if otherIdx !== slot.index}
                                  {@const op = playerMap.get(otherId)}
                                  {#if op}
                                    <option value={op.id}>
                                      ⇄ {slots[otherIdx]?.label ?? ""}: {op.name} ({op.position} · {op.overall})
                                    </option>
                                  {/if}
                                {/if}
                              {/each}
                            </optgroup>
                            {#if benchPlayers.some(isUnavailable)}
                              <optgroup label="Nicht verfügbar (gesperrt / verletzt)">
                                {#each benchPlayers.filter(isUnavailable) as up (up.id)}
                                  <option value={up.id} disabled>{benchOptionLabel(up)}</option>
                                {/each}
                              </optgroup>
                            {/if}
                          </select>
                        </div>
                      {/each}
                    </div>
                  </section>
                {/if}
              {/each}
            </div>
          {/if}
        </div>

        {#if options && sideOpt}
          <footer class="flex flex-wrap items-center justify-between gap-2.5 border-t border-white/15 bg-[#111111] p-4 md:px-5">
            <div class="flex flex-wrap gap-2">
              {#if sideOpt.is_custom}
                <button
                  type="button"
                  class="nv-btn-neutral"
                  disabled={saving}
                  onclick={resetLineup}>
                  Zurücksetzen (Auto)
                </button>
              {/if}
            </div>
            <button
              type="button"
              class="nv-btn-primary w-full sm:w-auto"
              disabled={saving || !canApplyLineups}
              data-testid="lineup-apply-btn"
              onclick={saveLineup}>
              {saving ? "Speichere …" : "Aufstellungen übernehmen"}
            </button>
          </footer>
        {/if}
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
