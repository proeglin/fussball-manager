<script lang="ts">
  import { tick } from "svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import {
    api,
    isTauri,
    type EditorClubDetail,
    type EditorClubSummary,
    type EditorPlayerView,
    type Position,
    type PositionGroupFilter,
  } from "./api";
  import { eur, formatDateDMY } from "./format";
  import Logo from "./Logo.svelte";
  import PlayerAttributesPanel from "./PlayerAttributesPanel.svelte";
  import { attributeKindForPosition, attributeSectionsForPosition, suggestAttributesFromStrength } from "./attributes";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { ALL_POSITIONS, POSITION_GROUPS, positionBadgeClass, positionGroupOf, positionLabel } from "./positions";
  import { customDbStorage } from "./storage";

  let {
    hasActiveSeason = false,
    onclose,
    onmutated,
    onachievements,
  }: {
    hasActiveSeason?: boolean;
    onclose: () => void;
    onmutated?: () => void;
    onachievements?: () => void;
  } = $props();

  let clubs = $state<EditorClubSummary[]>([]);
  let loadingClubs = $state(true);
  let searchQuery = $state("");
  let leagueFilter = $state("all");

  let selectedClubName = $state<string | null>(null);
  let clubDetail = $state<EditorClubDetail | null>(null);
  let loadingClub = $state(false);

  let busy = $state(false);
  let bannerSuccess = $state("");
  let bannerError = $state("");

  // Formular: Neuen Spieler hinzufügen
  let formOpen = $state(true);
  let inputFirstName = $state("");
  let inputLastName = $state("");
  let inputPosition = $state<"" | Position>("");
  let inputBirthDate = $state("");
  let inputStrength = $state<string | number | null>("");
  let inputMarketValueM = $state<string | number | null>("");
  let inputContractUntil = $state<string | number | null>("");
  let inputAttrs = $state<Record<string, string | number | null>>({});
  let attrErrors = $state<Record<string, string>>({});
  let fieldErrors = $state<Partial<Record<"first_name" | "last_name" | "position" | "birth_date" | "strength" | "market_value" | "contract_until" | "attributes", string>>>({});
  let formErrorSummary = $state("");
  let formErrorBannerEl = $state<HTMLDivElement | null>(null);

  // Aufklappbare Detailwerte in der Editor-Kaderliste
  let expandedPlayerKey = $state<string | null>(null);

  const activeAttrSections = $derived(inputPosition ? attributeSectionsForPosition(inputPosition) : []);
  const composedDisplayName = $derived.by(() => {
    const f = inputFirstName.trim();
    const l = inputLastName.trim();
    return f ? `${f} ${l}`.trim() : l;
  });

  // Inline-Bestätigungen
  let confirmRemoveKey = $state<string | null>(null);
  let confirmResetClub = $state(false);
  let confirmResetAll = $state(false);

  const leagueOptions = $derived.by(() => {
    const seen = new Map<string, string>();
    for (const c of clubs) {
      if (!seen.has(c.league_id)) {
        seen.set(c.league_id, c.league_name);
      }
    }
    return Array.from(seen.entries());
  });

  const filteredClubs = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return clubs.filter((c) => {
      if (leagueFilter !== "all" && c.league_id !== leagueFilter) return false;
      if (!q) return true;
      return (
        c.club_name.toLowerCase().includes(q) ||
        c.short.toLowerCase().includes(q) ||
        c.league_name.toLowerCase().includes(q) ||
        c.country.toLowerCase().includes(q)
      );
    });
  });

  const modifiedClubCount = $derived(clubs.filter((c) => c.modified).length);

  async function refreshClubs(keepSelection = true) {
    loadingClubs = true;
    try {
      const list = await api.editorListClubs();
      clubs = list;
      onachievements?.();
      if (!keepSelection || !selectedClubName || !list.some((c) => c.club_name === selectedClubName)) {
        const first = list[0]?.club_name ?? null;
        if (first) {
          await selectClub(first);
        }
      }
    } catch (e) {
      bannerError = String(e);
    } finally {
      loadingClubs = false;
    }
  }

  async function selectClub(clubName: string) {
    selectedClubName = clubName;
    confirmRemoveKey = null;
    confirmResetClub = false;
    expandedPlayerKey = null;
    bannerError = "";
    loadingClub = true;
    try {
      clubDetail = await api.editorGetClub(clubName);
    } catch (e) {
      bannerError = String(e);
    } finally {
      loadingClub = false;
    }
  }

  refreshClubs(false);

  function updateClubSummaryFromDetail(detail: EditorClubDetail) {
    clubs = clubs.map((c) =>
      c.club_name === detail.club_name
        ? {
            ...c,
            player_count: detail.player_count,
            modified: detail.modified,
            added_count: detail.added_count,
            removed_count: detail.removed_count,
          }
        : c,
    );
  }

  function calcAgeAtSeasonStart(iso: string): number | null {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
    if (!m) return null;
    const year = Number(m[1]);
    const month = Number(m[2]);
    const day = Number(m[3]);
    if (month < 1 || month > 12) return null;
    const isLeap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
    const maxDays = [0, 31, isLeap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month];
    if (day < 1 || day > maxDays) return null;
    let age = 2026 - year;
    if (8 < month || (8 === month && 1 < day)) age -= 1;
    return age;
  }

  function estimateMarketValue() {
    const strVal = Number(inputStrength);
    if (!Number.isFinite(strVal) || strVal < 35 || strVal > 99) {
      fieldErrors = {
        ...fieldErrors,
        strength: "Für die Schätzung zuerst eine gültige Stärke (35–99) eingeben.",
      };
      return;
    }
    const age = calcAgeAtSeasonStart(inputBirthDate) ?? 24;
    const base = 50_000 * Math.pow(1.185, Math.round(strVal) - 44);
    const ageFactor =
      age <= 18
        ? 1.15
        : age <= 21
          ? 1.25
          : age <= 25
            ? 1.12
            : age <= 28
              ? 1.0
              : age <= 30
                ? 0.78
                : age <= 32
                  ? 0.55
                  : age <= 34
                    ? 0.35
                    : age <= 36
                      ? 0.2
                      : 0.12;
    const clubStr = clubDetail?.strength ?? 78;
    const clubFactor = Math.max(0.8, Math.min(1.08, 0.8 + (clubStr - 60) * 0.01));
    const raw = base * ageFactor * clubFactor;
    const step = raw >= 1_000_000 ? 100_000 : 50_000;
    const eurVal = Math.max(100_000, Math.min(180_000_000, Math.round(raw / step) * step));
    inputMarketValueM = (eurVal / 1_000_000).toFixed(1);
    if (!String(inputContractUntil ?? "").trim()) {
      inputContractUntil = age <= 24 ? 2030 : age <= 30 ? 2029 : 2028;
    }
    const next = { ...fieldErrors };
    delete next.market_value;
    delete next.contract_until;
    fieldErrors = next;
  }

  function suggestAttributes() {
    if (!inputPosition) {
      fieldErrors = {
        ...fieldErrors,
        position: "Für den Vorschlag zuerst eine Position auswählen.",
      };
      return;
    }
    const strVal = Number(inputStrength);
    if (!Number.isFinite(strVal) || strVal < 35 || strVal > 99) {
      fieldErrors = {
        ...fieldErrors,
        strength: "Für den Vorschlag zuerst eine gültige Stärke (35–99) eingeben.",
      };
      return;
    }
    const suggested = suggestAttributesFromStrength(inputPosition, strVal) as unknown as Record<string, unknown>;
    const nextAttrs: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(inputPosition)) {
      for (const f of sec.fields) {
        const v = suggested[f.key];
        nextAttrs[f.key] = typeof v === "number" ? v : "";
      }
    }
    inputAttrs = nextAttrs;
    attrErrors = {};
    clearFieldError("attributes");
  }

  function handlePositionChange() {
    clearFieldError("position");
    attrErrors = {};
    clearFieldError("attributes");
    if (!inputPosition) {
      inputAttrs = {};
      return;
    }
    // Behalte vorhandene kompatible Werte (z. B. die 6 Hauptwerte beim Wechsel zwischen Feldpositionen)
    const next: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(inputPosition)) {
      for (const f of sec.fields) {
        next[f.key] = inputAttrs[f.key] ?? "";
      }
    }
    inputAttrs = next;
  }

  function validateForm(): {
    name: string;
    first_name: string;
    last_name: string;
    position: Position;
    birth_date: string;
    strength: number;
    market_value: number;
    contract_until: number;
    attributes: Record<string, unknown>;
  } | null {
    const errs: Partial<Record<"first_name" | "last_name" | "position" | "birth_date" | "strength" | "market_value" | "contract_until" | "attributes", string>> = {};
    const nextAttrErrors: Record<string, string> = {};

    const trimmedFirst = inputFirstName.trim();
    const trimmedLast = inputLastName.trim();
    const displayName = trimmedFirst ? `${trimmedFirst} ${trimmedLast}`.trim() : trimmedLast;

    if (!trimmedLast) {
      errs.last_name = "Bitte einen Nachnamen oder Künstlernamen eingeben.";
    } else if (displayName.length < 2) {
      errs.last_name = "Der Spielername muss mindestens 2 Zeichen lang sein.";
    } else if (displayName.length > 80) {
      errs.last_name = "Der Spielername darf höchstens 80 Zeichen lang sein.";
    }

    if (!inputPosition || !ALL_POSITIONS.includes(inputPosition)) {
      errs.position = "Bitte eine Position auswählen.";
    }

    const trimmedDate = inputBirthDate.trim();
    if (!trimmedDate) {
      errs.birth_date = "Bitte ein Geburtsdatum eingeben.";
    } else {
      const age = calcAgeAtSeasonStart(trimmedDate);
      if (age === null) {
        errs.birth_date = "Ungültiges Kalenderdatum (Format JJJJ-MM-TT erforderlich).";
      } else if (age < 15 || age > 50) {
        errs.birth_date = `Unrealistisches Alter (${age} Jahre zur Saison 2026/27): erlaubt sind 15 bis 50 Jahre.`;
      }
    }

    const strRaw = String(inputStrength ?? "").trim();
    const strNum = Number(strRaw);
    if (!strRaw || !Number.isInteger(strNum)) {
      errs.strength = "Bitte eine ganze Zahl zwischen 35 und 99 eingeben.";
    } else if (strNum < 35 || strNum > 99) {
      errs.strength = "Stärke muss zwischen 35 und 99 liegen.";
    }

    const mvRaw = String(inputMarketValueM ?? "").trim().replace(",", ".");
    const mvNum = Number(mvRaw);
    if (!mvRaw || !Number.isFinite(mvNum) || mvNum <= 0) {
      errs.market_value = "Bitte einen Marktwert größer als 0 Mio. € eingeben.";
    } else if (mvNum < 0.1 || mvNum > 500) {
      errs.market_value = "Marktwert muss zwischen 0,1 Mio. € und 500 Mio. € liegen.";
    }

    const cuRaw = String(inputContractUntil ?? "").trim();
    const cuNum = Number(cuRaw);
    if (!cuRaw || !Number.isInteger(cuNum)) {
      errs.contract_until = "Bitte ein Vertragsende (Jahr 2027–2036) eingeben.";
    } else if (cuNum < 2027 || cuNum > 2036) {
      errs.contract_until = "Vertragsende muss zwischen 2027 und 2036 liegen.";
    }

    const parsedAttrs: Record<string, unknown> = {};
    if (inputPosition && ALL_POSITIONS.includes(inputPosition)) {
      parsedAttrs.kind = attributeKindForPosition(inputPosition);
      for (const sec of attributeSectionsForPosition(inputPosition)) {
        for (const f of sec.fields) {
          const raw = String(inputAttrs[f.key] ?? "").trim();
          const num = Number(raw);
          if (!raw || !Number.isInteger(num) || num < 1 || num > 99) {
            nextAttrErrors[f.key] = "1–99";
          } else {
            parsedAttrs[f.key] = num;
          }
        }
      }
      const missingCount = Object.keys(nextAttrErrors).length;
      if (missingCount > 0) {
        errs.attributes = `${missingCount} Detailwert${missingCount === 1 ? "" : "e"} fehlt oder liegt außerhalb 1–99 (Tipp: „Werte aus Stärke vorschlagen“).`;
      }
    }

    if (!errs.last_name && !errs.birth_date && clubDetail) {
      const lower = displayName.toLowerCase();
      const dup = clubDetail.players.some(
        (p) => p.name.trim().toLowerCase() === lower && (p.birth_date ?? "").trim() === trimmedDate,
      );
      if (dup) {
        errs.last_name = `„${displayName}“ (${trimmedDate}) existiert in diesem Verein bereits.`;
      }
    }

    fieldErrors = errs;
    attrErrors = nextAttrErrors;
    const count = Object.keys(errs).length;
    if (count > 0) {
      formErrorSummary =
        count === 1
          ? "Bitte das markierte Pflichtfeld korrigieren."
          : `Bitte alle ${count} markierten Pflichtbereiche vollständig und gültig ausfüllen.`;
      return null;
    }

    formErrorSummary = "";
    return {
      name: displayName,
      first_name: trimmedFirst,
      last_name: trimmedLast,
      position: inputPosition as Position,
      birth_date: trimmedDate,
      strength: strNum,
      market_value: Math.round(mvNum * 1_000_000),
      contract_until: cuNum,
      attributes: parsedAttrs,
    };
  }

  function clearFieldError(field: "first_name" | "last_name" | "position" | "birth_date" | "strength" | "market_value" | "contract_until" | "attributes") {
    if (!fieldErrors[field]) return;
    const next = { ...fieldErrors };
    delete next[field];
    fieldErrors = next;
    if (Object.keys(next).length === 0) {
      formErrorSummary = "";
    }
  }

  function clearAttrError(key: string) {
    if (!attrErrors[key]) return;
    const next = { ...attrErrors };
    delete next[key];
    attrErrors = next;
    if (Object.keys(next).length === 0) {
      clearFieldError("attributes");
    }
  }

  async function handleAddPlayer(e: SubmitEvent) {
    e.preventDefault();
    if (!clubDetail || busy) return;
    bannerSuccess = "";
    bannerError = "";

    const valid = validateForm();
    if (!valid) {
      tick().then(() => {
        formErrorBannerEl?.scrollIntoView({ behavior: "smooth", block: "nearest" });
        formErrorBannerEl?.focus({ preventScroll: true });
      });
      return;
    }

    busy = true;
    try {
      const updated = await api.editorAddPlayer(clubDetail.club_name, valid);
      await customDbStorage.persistFromCore();
      clubDetail = updated;
      updateClubSummaryFromDetail(updated);
      onmutated?.();
      inputFirstName = "";
      inputLastName = "";
      inputPosition = "";
      inputBirthDate = "";
      inputStrength = "";
      inputMarketValueM = "";
      inputContractUntil = "";
      inputAttrs = {};
      attrErrors = {};
      fieldErrors = {};
      formErrorSummary = "";
      const syncHint =
        hasActiveSeason && updated.live_synced
          ? " (dauerhaft gespeichert & in laufende Saison übernommen)"
          : " (dauerhaft in Datenbank gespeichert)";
      bannerSuccess = `Spieler „${valid.name}“ (${valid.position}, Stärke ${valid.strength}) hinzugefügt${syncHint}.`;
    } catch (err) {
      bannerError = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleRemovePlayer(player: EditorPlayerView) {
    if (!clubDetail || busy) return;
    bannerSuccess = "";
    bannerError = "";
    busy = true;
    try {
      const updated = await api.editorRemovePlayer(clubDetail.club_name, player.player_key);
      await customDbStorage.persistFromCore();
      clubDetail = updated;
      updateClubSummaryFromDetail(updated);
      confirmRemoveKey = null;
      onmutated?.();
      const syncHint =
        hasActiveSeason && updated.live_synced === false
          ? " (dauerhaft entfernt; greift ab der nächsten neuen Saison)"
          : hasActiveSeason && updated.live_synced
            ? " (dauerhaft entfernt & aus aktuellem Kader übernommen)"
            : " (dauerhaft aus Datenbank entfernt)";
      bannerSuccess = `Spieler „${player.name}“ entfernt${syncHint}.`;
    } catch (err) {
      bannerError = String(err);
      confirmRemoveKey = null;
    } finally {
      busy = false;
    }
  }

  async function handleResetClub() {
    if (!clubDetail || busy) return;
    bannerSuccess = "";
    bannerError = "";
    busy = true;
    try {
      const updated = await api.editorResetClub(clubDetail.club_name);
      await customDbStorage.persistFromCore();
      clubDetail = updated;
      updateClubSummaryFromDetail(updated);
      confirmResetClub = false;
      onmutated?.();
      bannerSuccess = `Kader von „${updated.club_name}“ auf Standarddaten zurückgesetzt.`;
    } catch (err) {
      bannerError = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleResetAll() {
    if (busy) return;
    bannerSuccess = "";
    bannerError = "";
    busy = true;
    try {
      await api.editorResetAll();
      await customDbStorage.persistFromCore();
      confirmResetAll = false;
      await refreshClubs(true);
      if (selectedClubName) {
        clubDetail = await api.editorGetClub(selectedClubName);
      }
      onmutated?.();
      bannerSuccess = "Alle Datenbank-Änderungen wurden auf die Werkseinstellungen zurückgesetzt.";
    } catch (err) {
      bannerError = String(err);
    } finally {
      busy = false;
    }
  }

  const byGroup = (groupId: PositionGroupFilter): EditorPlayerView[] =>
    (clubDetail?.players ?? [])
      .filter((p) => positionGroupOf(p.position) === groupId)
      .sort((a, b) => b.strength - a.strength || a.name.localeCompare(b.name, "de"));

  const born = (d?: string | null) => (d ? formatDateDMY(d) : "–");
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-4">
      <Dialog.Content
        class="relative flex h-[92dvh] max-h-[92dvh] w-full max-w-6xl flex-col overflow-hidden rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <!-- Modal-Kopf -->
        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] px-4 py-3.5">
          <div class="min-w-0">
            <Dialog.Title class="flex flex-wrap items-center gap-2.5 text-xl font-bold text-nv-on-dark">
              <span>Datenbank-Editor</span>
              <span class="nv-badge nv-num border border-white/15 bg-[#1a1a1a] text-nv-ash">
                {clubs.length} Vereine
              </span>
              {#if modifiedClubCount > 0}
                <span class="nv-badge nv-num border border-nv-primary/50 bg-nv-primary/15 text-nv-primary">
                  {modifiedClubCount} bearbeitet
                </span>
              {/if}
            </Dialog.Title>
            <Dialog.Description class="mt-0.5 text-xs text-nv-ash">
              Änderungen werden dauerhaft in der Datenbank gespeichert ({isTauri
                ? "custom-db/squad-overrides.json"
                : "IndexedDB"}).
            </Dialog.Description>
          </div>
          <Dialog.CloseTrigger class="nv-btn-neutral size-11 shrink-0 p-0 text-lg" aria-label="Schließen">
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <!-- 2-Spalten-Layout auf Desktop, gestapelt auf iPad Hochkant / Mobil -->
        <div class="flex min-h-0 flex-1 flex-col lg:flex-row">
          <!-- Linke Spalte / Oben: Mannschaftssuche -->
          <aside
            class="flex max-h-[34dvh] shrink-0 flex-col border-b border-white/15 bg-[#111111] lg:max-h-none lg:w-80 lg:border-r lg:border-b-0">
            <div class="space-y-2 border-b border-white/12 p-3">
              <input
                type="search"
                class="nv-field w-full text-sm"
                placeholder="Mannschaft suchen …"
                aria-label="Mannschaft suchen"
                bind:value={searchQuery} />
              <div class="flex items-center gap-2">
                <select
                  class="nv-field min-w-0 flex-1 py-2 text-xs"
                  aria-label="Liga filtern"
                  bind:value={leagueFilter}>
                  <option value="all">Alle Ligen ({clubs.length})</option>
                  {#each leagueOptions as [id, name] (id)}
                    <option value={id}>{name}</option>
                  {/each}
                </select>
                <span class="nv-num shrink-0 text-xs font-bold text-nv-ash">
                  {filteredClubs.length} Treffer
                </span>
              </div>
            </div>

            <div class="scroll-y min-h-0 flex-1 p-2">
              {#if loadingClubs}
                <p class="p-3 text-sm text-nv-ash">Lade Vereinsdatenbank …</p>
              {:else if filteredClubs.length === 0}
                <p class="p-3 text-sm text-nv-ash">Keine Mannschaft gefunden.</p>
              {:else}
                <ul class="space-y-1">
                  {#each filteredClubs as c (c.club_name)}
                    {@const active = selectedClubName === c.club_name}
                    <li>
                      <button
                        type="button"
                        class="touch flex w-full items-center gap-2.5 rounded-[2px] border px-2.5 py-2 text-left transition-colors {active
                          ? 'border-nv-primary bg-nv-surface-elevated text-nv-on-dark'
                          : 'border-transparent bg-transparent text-nv-on-dark hover:border-white/15 hover:bg-[#181818]'}"
                        onclick={() => selectClub(c.club_name)}>
                        <Logo name={c.club_name} size={26} />
                        <span class="min-w-0 flex-1">
                          <span class="block truncate text-sm font-bold leading-tight">{c.club_name}</span>
                          <span class="block truncate text-xs text-nv-ash">
                            {c.league_name} · <span class="nv-num">{c.player_count} Spieler</span>
                          </span>
                        </span>
                        {#if c.modified}
                          <span class="nv-badge border border-nv-primary/50 bg-nv-primary/15 text-[11px] text-nv-primary">
                            Bearbeitet
                          </span>
                        {/if}
                      </button>
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>

            {#if modifiedClubCount > 0}
              <div class="border-t border-white/12 p-2.5">
                {#if confirmResetAll}
                  <div class="flex flex-wrap items-center justify-between gap-2">
                    <span class="text-xs font-bold text-nv-warning-bright">Alle zurücksetzen?</span>
                    <div class="flex items-center gap-1.5">
                      <button
                        type="button"
                        class="nv-btn-danger min-h-9 px-2.5 py-1 text-xs"
                        onclick={handleResetAll}
                        disabled={busy}>
                        Ja
                      </button>
                      <button
                        type="button"
                        class="nv-btn-neutral min-h-9 px-2.5 py-1 text-xs"
                        onclick={() => (confirmResetAll = false)}
                        disabled={busy}>
                        Abbrechen
                      </button>
                    </div>
                  </div>
                {:else}
                  <button
                    type="button"
                    class="nv-btn-neutral w-full text-xs"
                    onclick={() => (confirmResetAll = true)}
                    disabled={busy}>
                    Alle Änderungen zurücksetzen ({modifiedClubCount})
                  </button>
                {/if}
              </div>
            {/if}
          </aside>

          <!-- Rechte Spalte / Hauptbereich: Gewählter Verein -->
          <section class="scroll-y min-h-0 min-w-0 flex-1 space-y-5 p-4 md:p-5">
            {#if loadingClub && !clubDetail}
              <p class="text-sm text-nv-ash">Lade Kader …</p>
            {:else if clubDetail}
              <!-- Vereins-Kopf -->
              <div class="nv-subpanel flex flex-col gap-3 p-4 sm:flex-row sm:items-center sm:justify-between">
                <div class="flex min-w-0 items-center gap-3">
                  <Logo name={clubDetail.club_name} size={44} />
                  <div class="min-w-0">
                    <h3 class="truncate text-lg font-bold text-nv-on-dark md:text-xl">{clubDetail.club_name}</h3>
                    <p class="nv-num mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-nv-ash">
                      <span>{clubDetail.league_name}</span>
                      <span>·</span>
                      <span>{clubDetail.player_count} Spieler</span>
                      <span>·</span>
                      <span>Grundstärke {clubDetail.strength}</span>
                      {#if clubDetail.modified}
                        <span class="nv-badge border border-nv-primary/50 bg-nv-primary/15 text-[11px] text-nv-primary">
                          +{clubDetail.added_count} / −{clubDetail.removed_count}
                        </span>
                      {/if}
                    </p>
                  </div>
                </div>

                {#if clubDetail.modified}
                  <div class="flex shrink-0 flex-wrap items-center gap-2">
                    {#if confirmResetClub}
                      <span class="text-xs font-bold text-nv-warning-bright">Zurücksetzen?</span>
                      <button
                        type="button"
                        class="nv-btn-danger min-h-10 px-3 text-xs"
                        onclick={handleResetClub}
                        disabled={busy}>
                        Ja
                      </button>
                      <button
                        type="button"
                        class="nv-btn-neutral min-h-10 px-3 text-xs"
                        onclick={() => (confirmResetClub = false)}
                        disabled={busy}>
                        Abbrechen
                      </button>
                    {:else}
                      <button
                        type="button"
                        class="nv-btn-neutral text-xs"
                        onclick={() => (confirmResetClub = true)}
                        disabled={busy}>
                        Verein zurücksetzen
                      </button>
                    {/if}
                  </div>
                {/if}
              </div>

              {#if bannerSuccess}
                <p
                  role="status"
                  class="rounded-[2px] border border-nv-primary bg-nv-primary/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
                  {bannerSuccess}
                </p>
              {/if}
              {#if bannerError}
                <p
                  role="alert"
                  class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
                  {bannerError}
                </p>
              {/if}

              <!-- Neuen Spieler hinzufügen -->
              <div class="nv-subpanel overflow-hidden">
                <button
                  type="button"
                  class="touch flex w-full items-center justify-between gap-2 border-b border-white/10 bg-[#151515] px-4 py-3 text-left text-sm font-bold text-nv-on-dark"
                  aria-expanded={formOpen}
                  onclick={() => (formOpen = !formOpen)}>
                  <span class="flex items-center gap-2">
                    <span class="inline-block size-2 bg-nv-primary" aria-hidden="true"></span>
                    <span>Neuen Spieler hinzufügen</span>
                  </span>
                  <span class="text-xs font-bold text-nv-ash">{formOpen ? "Einklappen" : "Aufklappen"}</span>
                </button>

                {#if formOpen}
                  <form class="space-y-4 p-4" novalidate onsubmit={handleAddPlayer}>
                    {#if formErrorSummary}
                      <div
                        bind:this={formErrorBannerEl}
                        tabindex="-1"
                        role="alert"
                        class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3.5 py-2.5 text-sm font-bold text-nv-on-dark focus:outline-none">
                        {formErrorSummary}
                      </div>
                    {/if}

                    <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
                      <!-- Vorname (optional bei Künstlername) -->
                      <div class="space-y-1">
                        <label for="editor-player-firstname" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Vorname <span class="font-normal normal-case text-nv-stone">(leer bei Künstlername)</span>
                        </label>
                        <input
                          id="editor-player-firstname"
                          type="text"
                          maxlength="40"
                          placeholder="z. B. Lukas (leer für Rodri / Vini Jr.)"
                          class="nv-field w-full"
                          bind:value={inputFirstName}
                          oninput={() => clearFieldError("last_name")}
                          disabled={busy} />
                      </div>

                      <!-- Nachname / Künstlername -->
                      <div class="space-y-1">
                        <label for="editor-player-lastname" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Nachname / Künstlername <span class="text-nv-primary">*</span>
                        </label>
                        <input
                          id="editor-player-lastname"
                          type="text"
                          maxlength="60"
                          placeholder="z. B. Weber oder Pedri"
                          class="nv-field w-full {fieldErrors.last_name ? 'border-nv-error!' : ''}"
                          aria-invalid={fieldErrors.last_name ? "true" : undefined}
                          bind:value={inputLastName}
                          oninput={() => clearFieldError("last_name")}
                          disabled={busy} />
                        {#if fieldErrors.last_name}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.last_name}</p>
                        {:else if composedDisplayName}
                          <p class="text-[11px] text-nv-ash">
                            Anzeigename: <strong class="text-nv-on-dark">{composedDisplayName}</strong>
                            {#if !inputFirstName.trim()}
                              <span class="ml-1 text-nv-primary">(Künstlername)</span>
                            {/if}
                          </p>
                        {/if}
                      </div>

                      <!-- Position -->
                      <div class="space-y-1">
                        <label for="editor-player-position" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Position <span class="text-nv-primary">*</span>
                        </label>
                        <select
                          id="editor-player-position"
                          class="nv-field w-full {fieldErrors.position ? 'border-nv-error!' : ''}"
                          aria-invalid={fieldErrors.position ? "true" : undefined}
                          bind:value={inputPosition}
                          onchange={handlePositionChange}
                          disabled={busy}>
                          <option value="">Position wählen …</option>
                          {#each ALL_POSITIONS as pos (pos)}
                            <option value={pos}>{pos} – {positionLabel(pos)}</option>
                          {/each}
                        </select>
                        {#if fieldErrors.position}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.position}</p>
                        {/if}
                      </div>

                      <!-- Geburtsdatum -->
                      <div class="space-y-1">
                        <label for="editor-player-birth" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Geburtsdatum <span class="text-nv-primary">*</span>
                        </label>
                        <input
                          id="editor-player-birth"
                          type="date"
                          class="nv-field nv-num w-full {fieldErrors.birth_date ? 'border-nv-error!' : ''}"
                          aria-invalid={fieldErrors.birth_date ? "true" : undefined}
                          bind:value={inputBirthDate}
                          oninput={() => clearFieldError("birth_date")}
                          disabled={busy} />
                        {#if fieldErrors.birth_date}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.birth_date}</p>
                        {/if}
                      </div>

                      <!-- Stärke -->
                      <div class="space-y-1">
                        <label for="editor-player-strength" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Stärke (35–99) <span class="text-nv-primary">*</span>
                        </label>
                        <input
                          id="editor-player-strength"
                          type="number"
                          min="35"
                          max="99"
                          step="1"
                          placeholder="z. B. 78"
                          class="nv-field nv-num w-full {fieldErrors.strength ? 'border-nv-error!' : ''}"
                          aria-invalid={fieldErrors.strength ? "true" : undefined}
                          bind:value={inputStrength}
                          oninput={() => clearFieldError("strength")}
                          disabled={busy} />
                        {#if fieldErrors.strength}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.strength}</p>
                        {/if}
                      </div>

                      <!-- Marktwert -->
                      <div class="space-y-1">
                        <label for="editor-player-value" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Marktwert (Mio. €) <span class="text-nv-primary">*</span>
                        </label>
                        <div class="flex items-stretch gap-2">
                          <input
                            id="editor-player-value"
                            type="number"
                            min="0.1"
                            max="500"
                            step="0.1"
                            placeholder="z. B. 12.5"
                            class="nv-field nv-num min-w-0 flex-1 {fieldErrors.market_value ? 'border-nv-error!' : ''}"
                            aria-invalid={fieldErrors.market_value ? "true" : undefined}
                            bind:value={inputMarketValueM}
                            oninput={() => clearFieldError("market_value")}
                            disabled={busy} />
                          <button
                            type="button"
                            class="nv-btn-neutral shrink-0 px-3 text-xs"
                            title="Marktwert anhand von Stärke und Geburtsdatum vorschlagen"
                            onclick={estimateMarketValue}
                            disabled={busy}>
                            Schätzen
                          </button>
                        </div>
                        {#if fieldErrors.market_value}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.market_value}</p>
                        {/if}
                      </div>

                      <!-- Vertrag bis (Jahr) -->
                      <div class="space-y-1">
                        <label for="editor-player-contract" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Vertrag bis (Jahr) <span class="text-nv-primary">*</span>
                        </label>
                        <input
                          id="editor-player-contract"
                          type="number"
                          min="2027"
                          max="2036"
                          step="1"
                          placeholder="z. B. 2029 (2027–2036)"
                          class="nv-field nv-num w-full {fieldErrors.contract_until ? 'border-nv-error!' : ''}"
                          aria-invalid={fieldErrors.contract_until ? "true" : undefined}
                          bind:value={inputContractUntil}
                          oninput={() => clearFieldError("contract_until")}
                          disabled={busy} />
                        {#if fieldErrors.contract_until}
                          <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.contract_until}</p>
                        {/if}
                      </div>
                    </div>

                    <!-- Positionsabhängige Detailwerte (FC 27) -->
                    <div class="space-y-3 rounded-[2px] border border-white/12 bg-[#111111] p-3.5">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <div>
                          <h5 class="text-xs font-bold uppercase tracking-wider text-nv-on-dark">
                            Detailattribute (1–99) <span class="text-nv-primary">*</span>
                          </h5>
                          <p class="text-[11px] text-nv-ash">
                            {#if inputPosition}
                              Positionsgruppe: {positionLabel(inputPosition)} ({inputPosition})
                            {:else}
                              Bitte zuerst eine Position wählen, um die passenden Detailwerte anzuzeigen.
                            {/if}
                          </p>
                        </div>
                        <button
                          type="button"
                          class="nv-btn-outline min-h-11 px-3 py-1.5 text-xs"
                          onclick={suggestAttributes}
                          disabled={busy || !inputPosition}>
                          Werte aus Stärke vorschlagen
                        </button>
                      </div>

                      {#if fieldErrors.attributes}
                        <p class="text-xs font-bold text-[#ff8a8a]">{fieldErrors.attributes}</p>
                      {/if}

                      {#if inputPosition}
                        <div class="space-y-3">
                          {#each activeAttrSections as sec (sec.title)}
                            <div class="space-y-2">
                              <div class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                {sec.title}
                              </div>
                              <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
                                {#each sec.fields as f (f.key)}
                                  <div class="space-y-1">
                                    <label
                                      for="editor-attr-{f.key}"
                                      class="block truncate text-[11px] font-bold text-nv-on-dark-mute">
                                      {f.label}
                                    </label>
                                    <input
                                      id="editor-attr-{f.key}"
                                      type="number"
                                      min="1"
                                      max="99"
                                      step="1"
                                      placeholder="1–99"
                                      class="nv-field nv-num w-full py-1.5 text-sm {attrErrors[f.key] ? 'border-nv-error!' : ''}"
                                      aria-invalid={attrErrors[f.key] ? "true" : undefined}
                                      bind:value={inputAttrs[f.key]}
                                      oninput={() => clearAttrError(f.key)}
                                      disabled={busy} />
                                  </div>
                                {/each}
                              </div>
                            </div>
                          {/each}
                        </div>
                      {/if}
                    </div>

                    <div class="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-3">
                      <span class="text-xs text-nv-ash">Alle mit <span class="text-nv-primary">*</span> markierten Felder sind Pflicht.</span>
                      <button type="submit" class="nv-btn-primary px-6" disabled={busy}>
                        Spieler hinzufügen
                      </button>
                    </div>
                  </form>
                {/if}
              </div>

              <!-- Spielerliste des Vereins -->
              <div class="space-y-5">
                {#each POSITION_GROUPS as group (group.id)}
                  {@const list = byGroup(group.id)}
                  <section>
                    <h4 class="mb-2 flex items-center gap-2 text-sm font-bold uppercase tracking-wider text-nv-on-dark">
                      <span>{group.label}</span>
                      <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">{list.length}</span>
                    </h4>
                    <div class="scroll-x rounded-[2px] border border-white/12">
                      <table class="data-table">
                        <thead>
                          <tr>
                            <th>Name</th>
                            <th>Pos</th>
                            <th class="num">Alter</th>
                            <th>Geboren</th>
                            <th class="num">Stärke</th>
                            <th class="num">Marktwert</th>
                            <th class="num">Vertrag</th>
                            <th class="num">Aktion</th>
                          </tr>
                        </thead>
                        <tbody>
                          {#each list as p (p.player_key)}
                            {@const expanded = expandedPlayerKey === p.player_key}
                            <tr class={expanded ? "bg-nv-primary/10" : ""}>
                              <td>
                                <div class="flex items-center gap-2 whitespace-normal">
                                  <button
                                    type="button"
                                    class="touch -my-1.5 inline-flex items-center gap-1.5 py-1.5 text-left font-bold text-nv-on-dark hover:text-nv-primary"
                                    aria-expanded={expanded}
                                    onclick={() => (expandedPlayerKey = expanded ? null : p.player_key)}>
                                    <svg
                                      viewBox="0 0 12 12"
                                      class="size-3 shrink-0 text-nv-primary transition-transform {expanded ? 'rotate-90' : ''}"
                                      fill="currentColor"
                                      aria-hidden="true">
                                      <path d="M3 2l6 4-6 4V2z" />
                                    </svg>
                                    <span>{p.name}</span>
                                  </button>
                                  {#if p.is_custom}
                                    <span class="nv-badge bg-nv-primary text-[10px] text-nv-on-primary">NEU</span>
                                  {/if}
                                </div>
                              </td>
                              <td>
                                <span
                                  class="nv-badge {positionBadgeClass(p.position)}"
                                  title={positionLabel(p.position)}>
                                  {p.position}
                                </span>
                              </td>
                              <td class="num">{p.age}</td>
                              <td class="nv-num text-nv-on-dark-mute">{born(p.birth_date)}</td>
                              <td class="num">
                                <span class="nv-badge bg-nv-primary text-nv-on-primary">{p.strength}</span>
                              </td>
                              <td class="num font-semibold">{eur(p.market_value)}</td>
                              <td class="num nv-num {p.contract_until <= 2027 ? 'font-bold text-nv-warning-bright' : 'text-nv-on-dark-mute'}">
                                bis {p.contract_until}
                              </td>
                              <td class="num">
                                {#if confirmRemoveKey === p.player_key}
                                  <div class="inline-flex items-center justify-end gap-1.5">
                                    <span class="text-xs font-bold text-nv-warning-bright">Entfernen?</span>
                                    <button
                                      type="button"
                                      class="nv-btn-danger min-h-9 px-2.5 py-1 text-xs"
                                      onclick={() => handleRemovePlayer(p)}
                                      disabled={busy}>
                                      Ja
                                    </button>
                                    <button
                                      type="button"
                                      class="nv-btn-neutral min-h-9 px-2.5 py-1 text-xs"
                                      onclick={() => (confirmRemoveKey = null)}
                                      disabled={busy}>
                                      Abbrechen
                                    </button>
                                  </div>
                                {:else}
                                  <button
                                    type="button"
                                    class="nv-btn-danger min-h-9 px-3 py-1 text-xs"
                                    onclick={() => (confirmRemoveKey = p.player_key)}
                                    disabled={busy}>
                                    Entfernen
                                  </button>
                                {/if}
                              </td>
                            </tr>
                            {#if expanded}
                              <tr class="bg-black/40">
                                <td colspan="8" class="p-3 whitespace-normal">
                                  <div class="sticky left-0 w-full max-w-[calc(100vw-3rem)] min-w-0 sm:static sm:max-w-full">
                                    <PlayerAttributesPanel
                                      apiId={p.api_id}
                                      name={p.name}
                                      firstName={p.first_name}
                                      lastName={p.last_name}
                                      position={p.position}
                                      overall={p.strength}
                                      attributes={p.attributes} />
                                  </div>
                                </td>
                              </tr>
                            {/if}
                          {:else}
                            <tr><td colspan="8" class="text-nv-ash">Keine Spieler</td></tr>
                          {/each}
                        </tbody>
                      </table>
                    </div>
                  </section>
                {/each}
              </div>
            {:else}
              <p class="text-sm text-nv-ash">Bitte links eine Mannschaft auswählen.</p>
            {/if}
          </section>
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
