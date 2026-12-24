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
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import {
    attrBarClass,
    attributeKindForPosition,
    attributeSectionsForPosition,
    attrValueTextClass,
    computeOverallFromAttributes,
    getAttrValue,
    suggestAttributesFromStrength,
  } from "./attributes";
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

  type FormFieldKey =
    | "first_name"
    | "last_name"
    | "position"
    | "birth_date"
    | "market_value"
    | "contract_until"
    | "attributes";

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
  let formOpen = $state(false);
  let inputFirstName = $state("");
  let inputLastName = $state("");
  let inputPosition = $state<"" | Position>("");
  let inputBirthDate = $state("");
  let inputMarketValueM = $state<string | number | null>("");
  let inputContractUntil = $state<string | number | null>("");
  let inputAttrs = $state<Record<string, string | number | null>>({});
  let attrErrors = $state<Record<string, string>>({});
  let fieldErrors = $state<Partial<Record<FormFieldKey, string>>>({});
  let formErrorSummary = $state("");
  let formErrorBannerEl = $state<HTMLDivElement | null>(null);

  // Inline-Bearbeitung bestehender Spieler
  let editingPlayerKey = $state<string | null>(null);
  let editOriginalStrength = $state<number>(70);
  let editFirstName = $state("");
  let editLastName = $state("");
  let editPosition = $state<Position>("ST");
  let editBirthDate = $state("");
  let editHadBirthDate = $state(true);
  let editIsCustom = $state(false);
  let editMarketValueM = $state<string | number | null>("");
  let editContractUntil = $state<string | number | null>("");
  let editAttrs = $state<Record<string, string | number | null>>({});
  let editAttrErrors = $state<Record<string, string>>({});
  let editFieldErrors = $state<Partial<Record<FormFieldKey, string>>>({});
  let editErrorSummary = $state("");

  // Aufklappbare Detailwerte in der Editor-Kaderliste
  let expandedPlayerKey = $state<string | null>(null);

  const activeAttrSections = $derived(inputPosition ? attributeSectionsForPosition(inputPosition) : []);
  const editAttrSections = $derived(attributeSectionsForPosition(editPosition));

  const newComputedOvr = $derived.by(() =>
    inputPosition ? computeOverallFromAttributes(inputPosition, inputAttrs) : null,
  );
  const editComputedOvr = $derived.by(() =>
    editingPlayerKey ? computeOverallFromAttributes(editPosition, editAttrs) : null,
  );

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
    editingPlayerKey = null;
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
            edited_count: detail.edited_count ?? 0,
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

  function calcEstimatedMarketValueM(ovr: number, birthDateIso: string): { valueM: string; suggestedContract: number } {
    const age = calcAgeAtSeasonStart(birthDateIso) ?? 24;
    const base = 50_000 * Math.pow(1.185, Math.round(ovr) - 44);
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
    return {
      valueM: (eurVal / 1_000_000).toFixed(1),
      suggestedContract: age <= 24 ? 2030 : age <= 30 ? 2029 : 2028,
    };
  }

  function estimateNewMarketValue() {
    if (newComputedOvr === null) {
      fieldErrors = {
        ...fieldErrors,
        attributes: "Für die Schätzung zuerst Position & alle Einzelwerte (1–99) ausfüllen.",
      };
      return;
    }
    const { valueM, suggestedContract } = calcEstimatedMarketValueM(newComputedOvr, inputBirthDate);
    inputMarketValueM = valueM;
    if (!String(inputContractUntil ?? "").trim()) {
      inputContractUntil = suggestedContract;
    }
    const next = { ...fieldErrors };
    delete next.market_value;
    delete next.contract_until;
    fieldErrors = next;
  }

  function estimateEditMarketValue() {
    if (editComputedOvr === null) {
      editFieldErrors = {
        ...editFieldErrors,
        attributes: "Für die Schätzung zuerst alle Einzelwerte (1–99) gültig ausfüllen.",
      };
      return;
    }
    const { valueM } = calcEstimatedMarketValueM(editComputedOvr, editBirthDate);
    editMarketValueM = valueM;
    const next = { ...editFieldErrors };
    delete next.market_value;
    editFieldErrors = next;
  }

  function applyAttributePreset(targetOvr: number) {
    if (!inputPosition) {
      fieldErrors = {
        ...fieldErrors,
        position: "Für die Vorlage zuerst eine Position auswählen.",
      };
      return;
    }
    const suggested = suggestAttributesFromStrength(inputPosition, targetOvr) as unknown as Record<string, unknown>;
    const nextAttrs: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(inputPosition)) {
      for (const f of sec.fields) {
        const v = suggested[f.key];
        nextAttrs[f.key] = typeof v === "number" ? v : 70;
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
    // Vorhandene kompatible Werte behalten, neue Felder mit sinnvollen Basiswerten (72) vorbelegen
    const fallback = suggestAttributesFromStrength(inputPosition, 72) as unknown as Record<string, unknown>;
    const next: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(inputPosition)) {
      for (const f of sec.fields) {
        const existing = inputAttrs[f.key];
        const hasVal = existing !== undefined && existing !== null && String(existing).trim() !== "";
        next[f.key] = hasVal ? existing : (typeof fallback[f.key] === "number" ? (fallback[f.key] as number) : 72);
      }
    }
    inputAttrs = next;
  }

  function startEditingPlayer(p: EditorPlayerView) {
    confirmRemoveKey = null;
    bannerError = "";
    bannerSuccess = "";
    if (editingPlayerKey === p.player_key) {
      editingPlayerKey = null;
      return;
    }
    editingPlayerKey = p.player_key;
    expandedPlayerKey = null;
    editOriginalStrength = p.strength;
    editFirstName = p.first_name ?? "";
    editLastName = p.last_name || p.name;
    editPosition = p.position;
    editBirthDate = p.birth_date ?? "";
    editHadBirthDate = Boolean(p.birth_date);
    editIsCustom = p.is_custom;
    editMarketValueM = (p.market_value / 1_000_000).toFixed(1);
    editContractUntil = p.contract_until;
    const nextAttrs: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(p.position)) {
      for (const f of sec.fields) {
        nextAttrs[f.key] = getAttrValue(p.attributes, f.key);
      }
    }
    editAttrs = nextAttrs;
    editAttrErrors = {};
    editFieldErrors = {};
    editErrorSummary = "";
  }

  function cancelEditingPlayer() {
    editingPlayerKey = null;
    editAttrErrors = {};
    editFieldErrors = {};
    editErrorSummary = "";
  }

  function handleEditPositionChange() {
    clearEditFieldError("position");
    editAttrErrors = {};
    clearEditFieldError("attributes");
    const baseOvr = editComputedOvr ?? editOriginalStrength;
    const fallback = suggestAttributesFromStrength(editPosition, baseOvr) as unknown as Record<string, unknown>;
    const next: Record<string, string | number | null> = {};
    for (const sec of attributeSectionsForPosition(editPosition)) {
      for (const f of sec.fields) {
        const existing = editAttrs[f.key];
        const hasVal = existing !== undefined && existing !== null && String(existing).trim() !== "";
        next[f.key] = hasVal ? existing : (typeof fallback[f.key] === "number" ? (fallback[f.key] as number) : baseOvr);
      }
    }
    editAttrs = next;
  }

  function validateNewForm(): {
    name: string;
    first_name: string;
    last_name: string;
    position: Position;
    birth_date: string;
    market_value: number;
    contract_until: number;
    attributes: Record<string, unknown>;
    computedOvr: number;
  } | null {
    const errs: Partial<Record<FormFieldKey, string>> = {};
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
        errs.attributes = `${missingCount} Einzelwert${missingCount === 1 ? "" : "e"} fehlt oder liegt außerhalb 1–99.`;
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

    const pos = inputPosition as Position;
    const computedOvr = computeOverallFromAttributes(pos, parsedAttrs) ?? 70;
    formErrorSummary = "";
    return {
      name: displayName,
      first_name: trimmedFirst,
      last_name: trimmedLast,
      position: pos,
      birth_date: trimmedDate,
      market_value: Math.round(mvNum * 1_000_000),
      contract_until: cuNum,
      attributes: parsedAttrs,
      computedOvr,
    };
  }

  function validateEditForm(target: EditorPlayerView): {
    name: string;
    first_name: string;
    last_name: string;
    position: Position;
    birth_date: string | null;
    market_value: number;
    contract_until: number;
    attributes: Record<string, unknown>;
    computedOvr: number;
  } | null {
    const errs: Partial<Record<FormFieldKey, string>> = {};
    const nextAttrErrors: Record<string, string> = {};

    const trimmedFirst = editFirstName.trim();
    const trimmedLast = editLastName.trim();
    const displayName = trimmedFirst ? `${trimmedFirst} ${trimmedLast}`.trim() : trimmedLast;

    if (!trimmedLast) {
      errs.last_name = "Bitte einen Nachnamen oder Künstlernamen eingeben.";
    } else if (displayName.length < 2) {
      errs.last_name = "Der Spielername muss mindestens 2 Zeichen lang sein.";
    } else if (displayName.length > 80) {
      errs.last_name = "Der Spielername darf höchstens 80 Zeichen lang sein.";
    }

    if (!ALL_POSITIONS.includes(editPosition)) {
      errs.position = "Bitte eine gültige Position auswählen.";
    } else if (target.position === "TW" && editPosition !== "TW" && clubDetail) {
      const gkCount = clubDetail.players.filter((p) => p.position === "TW").length;
      if (gkCount <= 1) {
        errs.position = "Mindestens ein Torwart (TW) muss im Kader verbleiben.";
      }
    }

    const trimmedDate = editBirthDate.trim();
    if (!trimmedDate) {
      if (editHadBirthDate || editIsCustom) {
        errs.birth_date = "Bitte ein Geburtsdatum eingeben.";
      }
    } else {
      const age = calcAgeAtSeasonStart(trimmedDate);
      if (age === null) {
        errs.birth_date = "Ungültiges Kalenderdatum (Format JJJJ-MM-TT erforderlich).";
      } else if (age < 15 || age > 50) {
        errs.birth_date = `Unrealistisches Alter (${age} Jahre zur Saison 2026/27): erlaubt sind 15 bis 50 Jahre.`;
      }
    }

    const mvRaw = String(editMarketValueM ?? "").trim().replace(",", ".");
    const mvNum = Number(mvRaw);
    if (!mvRaw || !Number.isFinite(mvNum) || mvNum <= 0) {
      errs.market_value = "Bitte einen Marktwert größer als 0 Mio. € eingeben.";
    } else if (mvNum < 0.1 || mvNum > 500) {
      errs.market_value = "Marktwert muss zwischen 0,1 Mio. € und 500 Mio. € liegen.";
    }

    const cuRaw = String(editContractUntil ?? "").trim();
    const cuNum = Number(cuRaw);
    if (!cuRaw || !Number.isInteger(cuNum)) {
      errs.contract_until = "Bitte ein Vertragsende (Jahr 2027–2036) eingeben.";
    } else if (cuNum < 2027 || cuNum > 2036) {
      errs.contract_until = "Vertragsende muss zwischen 2027 und 2036 liegen.";
    }

    const parsedAttrs: Record<string, unknown> = {
      kind: attributeKindForPosition(editPosition),
    };
    for (const sec of attributeSectionsForPosition(editPosition)) {
      for (const f of sec.fields) {
        const raw = String(editAttrs[f.key] ?? "").trim();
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
      errs.attributes = `${missingCount} Einzelwert${missingCount === 1 ? "" : "e"} fehlt oder liegt außerhalb 1–99.`;
    }

    if (!errs.last_name && !errs.birth_date && trimmedDate && clubDetail) {
      const lower = displayName.toLowerCase();
      const dup = clubDetail.players.some(
        (p) =>
          p.player_key !== target.player_key &&
          p.name.trim().toLowerCase() === lower &&
          (p.birth_date ?? "").trim() === trimmedDate,
      );
      if (dup) {
        errs.last_name = `„${displayName}“ (${trimmedDate}) existiert in diesem Verein bereits.`;
      }
    }

    editFieldErrors = errs;
    editAttrErrors = nextAttrErrors;
    const count = Object.keys(errs).length;
    if (count > 0) {
      editErrorSummary =
        count === 1
          ? "Bitte das markierte Feld korrigieren."
          : `Bitte alle ${count} markierten Bereiche korrigieren.`;
      return null;
    }

    const computedOvr = computeOverallFromAttributes(editPosition, parsedAttrs) ?? target.strength;
    editErrorSummary = "";
    return {
      name: displayName,
      first_name: trimmedFirst,
      last_name: trimmedLast,
      position: editPosition,
      birth_date: trimmedDate ? trimmedDate : null,
      market_value: Math.round(mvNum * 1_000_000),
      contract_until: cuNum,
      attributes: parsedAttrs,
      computedOvr,
    };
  }

  function clearFieldError(field: FormFieldKey) {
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

  function clearEditFieldError(field: FormFieldKey) {
    if (!editFieldErrors[field]) return;
    const next = { ...editFieldErrors };
    delete next[field];
    editFieldErrors = next;
    if (Object.keys(next).length === 0) {
      editErrorSummary = "";
    }
  }

  function clearEditAttrError(key: string) {
    if (!editAttrErrors[key]) return;
    const next = { ...editAttrErrors };
    delete next[key];
    editAttrErrors = next;
    if (Object.keys(next).length === 0) {
      clearEditFieldError("attributes");
    }
  }

  async function handleAddPlayer(e: SubmitEvent) {
    e.preventDefault();
    if (!clubDetail || busy) return;
    bannerSuccess = "";
    bannerError = "";

    const valid = validateNewForm();
    if (!valid) {
      tick().then(() => {
        formErrorBannerEl?.scrollIntoView({ behavior: "smooth", block: "nearest" });
        formErrorBannerEl?.focus({ preventScroll: true });
      });
      return;
    }

    busy = true;
    try {
      const updated = await api.editorAddPlayer(clubDetail.club_name, {
        name: valid.name,
        first_name: valid.first_name,
        last_name: valid.last_name,
        position: valid.position,
        birth_date: valid.birth_date,
        market_value: valid.market_value,
        contract_until: valid.contract_until,
        attributes: valid.attributes,
      });
      await customDbStorage.persistFromCore();
      clubDetail = updated;
      updateClubSummaryFromDetail(updated);
      onmutated?.();
      inputFirstName = "";
      inputLastName = "";
      inputPosition = "";
      inputBirthDate = "";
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
      bannerSuccess = `Spieler „${valid.name}“ (${valid.position}, OVR ${valid.computedOvr}) hinzugefügt${syncHint}.`;
    } catch (err) {
      bannerError = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleSaveEditPlayer(e: SubmitEvent, target: EditorPlayerView) {
    e.preventDefault();
    if (!clubDetail || busy) return;
    bannerSuccess = "";
    bannerError = "";

    const valid = validateEditForm(target);
    if (!valid) return;

    busy = true;
    try {
      const updated = await api.editorEditPlayer(clubDetail.club_name, target.player_key, {
        name: valid.name,
        first_name: valid.first_name,
        last_name: valid.last_name,
        position: valid.position,
        birth_date: valid.birth_date ?? "",
        market_value: valid.market_value,
        contract_until: valid.contract_until,
        attributes: valid.attributes,
      });
      await customDbStorage.persistFromCore();
      clubDetail = updated;
      updateClubSummaryFromDetail(updated);
      editingPlayerKey = null;
      expandedPlayerKey = target.player_key;
      onmutated?.();
      const syncHint =
        hasActiveSeason && updated.live_synced
          ? " (dauerhaft gespeichert & in laufende Saison übernommen)"
          : " (dauerhaft in Datenbank gespeichert)";
      bannerSuccess = `Spieler „${valid.name}“ (${valid.position}, OVR ${valid.computedOvr}) aktualisiert${syncHint}.`;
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
      if (editingPlayerKey === player.player_key) editingPlayerKey = null;
      if (expandedPlayerKey === player.player_key) expandedPlayerKey = null;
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
      editingPlayerKey = null;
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
      editingPlayerKey = null;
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

  function safeAttrBarVal(val: string | number | null | undefined): number {
    const n = Number(val);
    return Number.isFinite(n) ? Math.max(1, Math.min(99, n)) : 0;
  }
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 lg:p-4">
      <Dialog.Content
        class="relative flex h-[92dvh] max-h-[92dvh] w-full max-w-[1220px] flex-col overflow-hidden rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="editor-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <!-- Modal-Kopf -->
        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] px-3.5 py-3 lg:px-4 lg:py-3.5">
          <div class="min-w-0">
            <Dialog.Title class="flex flex-wrap items-center gap-2 text-lg font-bold text-nv-on-dark lg:gap-2.5 lg:text-xl">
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
              Einzelwerte frei bearbeitbar · Gesamtwert (OVR) berechnet sich dynamisch · dauerhaft gespeichert ({isTauri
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

        <!-- Dauerhaftes 2-Spalten-Layout: Mannschaftsauswahl immer links, Spieler-Übersicht rechts -->
        <div
          class="grid min-h-0 flex-1 grid-cols-[clamp(185px,27%,285px)_minmax(0,1fr)] overflow-hidden"
          data-testid="editor-layout">
          <!-- Linke Spalte: Mannschaftssuche -->
          <aside
            class="flex min-h-0 min-w-0 flex-col overflow-hidden border-r border-white/15 bg-[#111111]"
            data-testid="editor-club-pane">
            <div class="space-y-2 border-b border-white/12 p-2.5 lg:p-3">
              <input
                type="search"
                class="nv-field w-full min-w-0 px-2.5 text-sm"
                placeholder="Mannschaft suchen …"
                aria-label="Mannschaft suchen"
                bind:value={searchQuery} />
              <div class="space-y-1.5">
                <select
                  class="nv-field w-full min-w-0 px-2.5 py-2 text-xs"
                  aria-label="Liga filtern"
                  bind:value={leagueFilter}>
                  <option value="all">Alle Ligen ({clubs.length})</option>
                  {#each leagueOptions as [id, name] (id)}
                    <option value={id}>{name}</option>
                  {/each}
                </select>
                <div class="flex items-center justify-between gap-2 text-[11px] font-bold text-nv-ash">
                  <span class="truncate">Vereine</span>
                  <span class="nv-num shrink-0">{filteredClubs.length} Treffer</span>
                </div>
              </div>
            </div>

            <div class="scroll-y min-h-0 flex-1 overflow-x-hidden p-1.5 lg:p-2">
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
                        class="touch flex w-full min-w-0 items-center gap-2 rounded-[2px] border px-2 py-2 text-left transition-colors {active
                          ? 'border-nv-primary bg-nv-surface-elevated text-nv-on-dark'
                          : 'border-transparent bg-transparent text-nv-on-dark hover:border-white/15 hover:bg-[#181818]'}"
                        onclick={() => selectClub(c.club_name)}>
                        <Logo name={c.club_name} size={24} />
                        <span class="min-w-0 flex-1">
                          <span class="block truncate text-xs font-bold leading-tight lg:text-sm">{c.club_name}</span>
                          <span class="block truncate text-[11px] text-nv-ash">
                            {c.league_name} · <span class="nv-num">{c.player_count} Sp.</span>
                          </span>
                        </span>
                        {#if c.modified}
                          <span
                            class="nv-badge shrink-0 border border-nv-primary/50 bg-nv-primary/15 px-1.5 text-[10px] text-nv-primary"
                            title="Bearbeitet">
                            Bearb.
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
                    class="nv-btn-neutral w-full px-2 py-2 text-center text-xs leading-snug whitespace-normal"
                    onclick={() => (confirmResetAll = true)}
                    disabled={busy}>
                    Alle Änderungen zurücksetzen ({modifiedClubCount})
                  </button>
                {/if}
              </div>
            {/if}
          </aside>

          <!-- Rechte Spalte / Hauptbereich: Gewählter Verein -->
          <section
            class="scroll-y min-h-0 min-w-0 space-y-4 overflow-x-hidden p-3 lg:space-y-5 lg:p-5"
            data-testid="editor-player-pane">
            {#if loadingClub && !clubDetail}
              <p class="text-sm text-nv-ash">Lade Kader …</p>
            {:else if clubDetail}
              <!-- Vereins-Kopf -->
              <div class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-3.5 lg:p-4">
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
                          +{clubDetail.added_count} / ~{clubDetail.edited_count ?? 0} / −{clubDetail.removed_count}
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
                  data-testid="editor-banner-success"
                  class="rounded-[2px] border border-nv-primary bg-nv-primary/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
                  {bannerSuccess}
                </p>
              {/if}
              {#if bannerError}
                <p
                  role="alert"
                  data-testid="editor-banner-error"
                  class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
                  {bannerError}
                </p>
              {/if}

              <!-- Neuen Spieler hinzufügen -->
              <div class="nv-subpanel overflow-hidden">
                <button
                  type="button"
                  class="touch flex w-full items-center justify-between gap-2 border-b border-white/10 bg-[#151515] px-4 py-3 text-left text-sm font-bold text-nv-on-dark"
                  data-testid="editor-toggle-add-form"
                  aria-expanded={formOpen}
                  onclick={() => (formOpen = !formOpen)}>
                  <span class="flex items-center gap-2">
                    <span class="inline-block size-2 bg-nv-primary" aria-hidden="true"></span>
                    <span>+ Neuen Spieler hinzufügen</span>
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
                      <!-- Vorname -->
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

                      <!-- Dynamischer Gesamtwert (READ-ONLY!) -->
                      <div class="space-y-1">
                        <span class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
                          Gesamtwert (OVR) <span class="font-normal normal-case text-nv-primary">· automatisch berechnet</span>
                        </span>
                        <div
                          class="flex min-h-[44px] items-center justify-between gap-2 rounded-[2px] border border-nv-primary/45 bg-[#0d140a] px-3 py-2"
                          aria-readonly="true"
                          data-testid="editor-new-ovr">
                          <span class="min-w-0 text-xs font-semibold leading-snug text-nv-ash">
                            {newComputedOvr !== null
                              ? "Live aus Einzelwerten berechnet (nicht manuell editierbar)"
                              : "Position & Einzelwerte eingeben"}
                          </span>
                          <span class="nv-badge nv-num shrink-0 bg-nv-primary px-2.5 py-1 text-sm font-black text-nv-on-primary">
                            {newComputedOvr ?? "–"}
                          </span>
                        </div>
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
                            title="Marktwert anhand von berechnetem OVR und Geburtsdatum vorschlagen"
                            onclick={estimateNewMarketValue}
                            disabled={busy || newComputedOvr === null}>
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
                            Einzelwerte / Detailattribute (1–99) <span class="text-nv-primary">*</span>
                          </h5>
                          <p class="text-[11px] text-nv-ash">
                            {#if inputPosition}
                              Positionsgruppe: {positionLabel(inputPosition)} ({inputPosition}) · jede Änderung aktualisiert den Gesamtwert live
                            {:else}
                              Bitte zuerst eine Position wählen, um die passenden Einzelwerte anzuzeigen.
                            {/if}
                          </p>
                        </div>
                        <div class="flex flex-wrap items-center gap-1.5">
                          <span class="text-[11px] font-bold uppercase text-nv-ash">Vorlage:</span>
                          {#each [65, 75, 85] as preset (preset)}
                            <button
                              type="button"
                              class="nv-btn-outline min-h-9 px-2.5 py-1 text-xs nv-num"
                              onclick={() => applyAttributePreset(preset)}
                              disabled={busy || !inputPosition}>
                              ~{preset}
                            </button>
                          {/each}
                        </div>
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
                                  {@const barVal = safeAttrBarVal(inputAttrs[f.key])}
                                  <div class="space-y-1">
                                    <label
                                      for="editor-attr-{f.key}"
                                      class="flex items-center justify-between gap-1 text-[11px] font-bold text-nv-on-dark-mute">
                                      <span class="truncate">{f.label}</span>
                                      <span class="nv-num {attrValueTextClass(barVal)}">{barVal || "–"}</span>
                                    </label>
                                    <input
                                      id="editor-attr-{f.key}"
                                      type="number"
                                      min="1"
                                      max="99"
                                      step="1"
                                      placeholder="1–99"
                                      class="nv-field nv-num w-full min-w-0 px-2.5 py-1.5 text-sm {attrErrors[f.key] ? 'border-nv-error!' : ''}"
                                      aria-invalid={attrErrors[f.key] ? "true" : undefined}
                                      bind:value={inputAttrs[f.key]}
                                      oninput={() => clearAttrError(f.key)}
                                      disabled={busy} />
                                    <div class="h-1 w-full overflow-hidden rounded-[1px] bg-white/10">
                                      <div class="h-full transition-all {attrBarClass(barVal)}" style="width: {barVal}%"></div>
                                    </div>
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
                    <div class="scroll-x max-w-full rounded-[2px] border border-white/12">
                      <table class="data-table text-xs">
                        <thead>
                          <tr>
                            <th class="!px-2 lg:!px-2.5">Name</th>
                            <th class="!px-1.5 lg:!px-2">Pos</th>
                            <th class="hidden min-[900px]:table-cell num !px-1.5 lg:!px-2">Alter</th>
                            <th class="hidden 2xl:table-cell !px-2">Geboren</th>
                            <th class="num !px-1.5 lg:!px-2">OVR</th>
                            <th class="num !px-1.5 lg:!px-2">Marktwert</th>
                            <th class="hidden min-[900px]:table-cell num !px-1.5 lg:!px-2">Vertrag</th>
                            <th class="num !px-2 lg:!px-2.5">Aktion</th>
                          </tr>
                        </thead>
                        <tbody>
                          {#each list as p (p.player_key)}
                            {@const expanded = expandedPlayerKey === p.player_key}
                            {@const editing = editingPlayerKey === p.player_key}
                            <tr class={editing || expanded ? "bg-nv-primary/10" : ""} data-editor-player-row={p.player_key}>
                              <td class="min-w-0 !px-2 lg:!px-2.5">
                                <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5 whitespace-normal">
                                  <button
                                    type="button"
                                    class="touch -my-1.5 inline-flex min-w-0 items-center gap-1.5 py-1.5 text-left text-xs font-bold text-nv-on-dark hover:text-nv-primary lg:text-sm"
                                    aria-expanded={expanded}
                                    onclick={() => {
                                      if (editing) {
                                        editingPlayerKey = null;
                                      } else {
                                        expandedPlayerKey = expanded ? null : p.player_key;
                                      }
                                    }}>
                                    <svg
                                      viewBox="0 0 12 12"
                                      class="size-3 shrink-0 text-nv-primary transition-transform {expanded || editing ? 'rotate-90' : ''}"
                                      fill="currentColor"
                                      aria-hidden="true">
                                      <path d="M3 2l6 4-6 4V2z" />
                                    </svg>
                                    <span class="min-w-0 break-words leading-tight">
                                      <span class="block">{p.name}</span>
                                      <span class="mt-0.5 block text-[11px] font-normal text-nv-ash min-[900px]:hidden">
                                        <span class="nv-num">{p.age} J.</span>
                                        <span> · </span>
                                        <span
                                          class="nv-num {p.contract_until <= 2027 ? 'font-bold text-nv-warning-bright' : ''}">
                                          bis {p.contract_until}
                                        </span>
                                      </span>
                                    </span>
                                  </button>
                                  {#if p.is_custom}
                                    <span class="nv-badge bg-nv-primary text-[10px] text-nv-on-primary">NEU</span>
                                  {:else if p.is_edited}
                                    <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-[10px] text-nv-primary">
                                      BEARBEITET
                                    </span>
                                  {/if}
                                </div>
                              </td>
                              <td class="!px-1.5 lg:!px-2">
                                <span
                                  class="nv-badge px-1.5 {positionBadgeClass(p.position)}"
                                  title={positionLabel(p.position)}>
                                  {p.position}
                                </span>
                              </td>
                              <td class="hidden min-[900px]:table-cell num !px-1.5 lg:!px-2">{p.age}</td>
                              <td class="hidden 2xl:table-cell nv-num !px-2 text-nv-on-dark-mute">{born(p.birth_date)}</td>
                              <td class="num !px-1.5 lg:!px-2">
                                <span
                                  class="nv-badge bg-nv-primary px-1.5 text-nv-on-primary lg:px-2"
                                  data-testid="editor-row-ovr">
                                  {p.strength}
                                </span>
                              </td>
                              <td class="num !px-1.5 font-semibold lg:!px-2">{eur(p.market_value)}</td>
                              <td
                                class="hidden min-[900px]:table-cell num nv-num !px-1.5 lg:!px-2 {p.contract_until <= 2027 ? 'font-bold text-nv-warning-bright' : 'text-nv-on-dark-mute'}">
                                {p.contract_until}
                              </td>
                              <td class="num !px-2 lg:!px-2.5">
                                {#if confirmRemoveKey === p.player_key}
                                  <div class="inline-flex flex-wrap items-center justify-end gap-1">
                                    <span class="text-[11px] font-bold text-nv-warning-bright lg:text-xs">Entfernen?</span>
                                    <button
                                      type="button"
                                      class="nv-btn-danger min-h-8 px-2 py-1 text-[11px] lg:text-xs"
                                      onclick={() => handleRemovePlayer(p)}
                                      disabled={busy}>
                                      Ja
                                    </button>
                                    <button
                                      type="button"
                                      class="nv-btn-neutral min-h-8 px-2 py-1 text-[11px] lg:text-xs"
                                      onclick={() => (confirmRemoveKey = null)}
                                      disabled={busy}>
                                      Abbrechen
                                    </button>
                                  </div>
                                {:else}
                                  <div class="inline-flex items-center justify-end gap-1 lg:gap-1.5">
                                    <button
                                      type="button"
                                      class="nv-btn-outline min-h-8 px-2 py-1 text-[11px] lg:px-2.5 lg:text-xs {editing ? 'bg-nv-primary/20' : ''}"
                                      data-testid="editor-edit-player-btn"
                                      onclick={() => startEditingPlayer(p)}
                                      disabled={busy}>
                                      {editing ? "Schließen" : "Bearbeiten"}
                                    </button>
                                    <button
                                      type="button"
                                      class="nv-btn-danger min-h-8 px-2 py-1 text-[11px] lg:text-xs"
                                      onclick={() => (confirmRemoveKey = p.player_key)}
                                      disabled={busy}>
                                      Entfernen
                                    </button>
                                  </div>
                                {/if}
                              </td>
                            </tr>

                            {#if editing}
                              <tr class="bg-black/55">
                                <td colspan="8" class="!p-2 !whitespace-normal lg:!p-3.5">
                                  <form
                                    class="relative min-w-0 space-y-3.5 rounded-[2px] border border-nv-primary/60 bg-[#0d1014] p-3 whitespace-normal text-nv-on-dark lg:space-y-4 lg:p-4"
                                    data-testid="editor-edit-panel"
                                    novalidate
                                    onsubmit={(e) => handleSaveEditPlayer(e, p)}>
                                    <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>

                                    <!-- Edit-Kopf mit Avatar + dynamischem read-only Gesamtwert -->
                                    <div class="flex flex-wrap items-center justify-between gap-3 border-b border-white/12 pb-3">
                                      <div class="flex min-w-0 items-center gap-3">
                                        <PlayerAvatar
                                          apiId={p.api_id}
                                          name={p.name}
                                          size={44} />
                                        <div class="min-w-0">
                                          <div class="flex flex-wrap items-center gap-2">
                                            <span class="text-sm font-bold text-nv-on-dark">
                                              Spieler bearbeiten: {p.name}
                                            </span>
                                            <span class="nv-badge {positionBadgeClass(editPosition)}">
                                              {editPosition}
                                            </span>
                                          </div>
                                          <p class="text-[11px] text-nv-ash">
                                            Alle Einzelwerte &amp; Stammdaten editierbar · Gesamtwert berechnet sich automatisch live
                                          </p>
                                        </div>
                                      </div>

                                      <!-- Read-only Live-OVR Anzeige -->
                                      <div
                                        class="flex shrink-0 items-center gap-2.5 rounded-[2px] border border-nv-primary/55 bg-[#111c0a] px-3 py-1.5"
                                        aria-readonly="true"
                                        data-testid="editor-edit-ovr-box">
                                        <div class="text-right">
                                          <div class="text-[10px] font-bold uppercase tracking-wider text-nv-primary">
                                            Gesamtwert (dynamisch)
                                          </div>
                                          <div class="text-[10px] text-nv-ash">
                                            Read-only · aus Einzelwerten
                                          </div>
                                        </div>
                                        <span
                                          class="nv-badge nv-num bg-nv-primary px-3 py-1 text-base font-black text-nv-on-primary"
                                          data-testid="editor-edit-ovr">
                                          {editComputedOvr ?? "–"}
                                        </span>
                                      </div>
                                    </div>

                                    {#if editErrorSummary}
                                      <p
                                        role="alert"
                                        class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-nv-on-dark">
                                        {editErrorSummary}
                                      </p>
                                    {/if}

                                    <!-- Metadaten-Grid -->
                                    <div class="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-first-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Vorname
                                        </label>
                                        <input
                                          id="edit-first-{p.player_key}"
                                          type="text"
                                          maxlength="40"
                                          class="nv-field w-full min-w-0 px-2.5 py-1.5 text-sm"
                                          bind:value={editFirstName}
                                          oninput={() => clearEditFieldError("last_name")}
                                          disabled={busy} />
                                      </div>

                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-last-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Nachname / Künstlername <span class="text-nv-primary">*</span>
                                        </label>
                                        <input
                                          id="edit-last-{p.player_key}"
                                          type="text"
                                          maxlength="60"
                                          class="nv-field w-full min-w-0 px-2.5 py-1.5 text-sm {editFieldErrors.last_name ? 'border-nv-error!' : ''}"
                                          bind:value={editLastName}
                                          oninput={() => clearEditFieldError("last_name")}
                                          disabled={busy} />
                                        {#if editFieldErrors.last_name}
                                          <p class="text-[11px] font-bold text-[#ff8a8a]">{editFieldErrors.last_name}</p>
                                        {/if}
                                      </div>

                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-pos-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Position <span class="text-nv-primary">*</span>
                                        </label>
                                        <select
                                          id="edit-pos-{p.player_key}"
                                          data-testid="editor-edit-position"
                                          class="nv-field w-full min-w-0 px-2.5 py-1.5 text-sm {editFieldErrors.position ? 'border-nv-error!' : ''}"
                                          bind:value={editPosition}
                                          onchange={handleEditPositionChange}
                                          disabled={busy}>
                                          {#each ALL_POSITIONS as pos (pos)}
                                            <option value={pos}>{pos} – {positionLabel(pos)}</option>
                                          {/each}
                                        </select>
                                        {#if editFieldErrors.position}
                                          <p class="text-[11px] font-bold text-[#ff8a8a]">{editFieldErrors.position}</p>
                                        {/if}
                                      </div>

                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-birth-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Geburtsdatum
                                        </label>
                                        <input
                                          id="edit-birth-{p.player_key}"
                                          type="date"
                                          class="nv-field nv-num w-full min-w-0 px-2.5 py-1.5 text-sm {editFieldErrors.birth_date ? 'border-nv-error!' : ''}"
                                          bind:value={editBirthDate}
                                          oninput={() => clearEditFieldError("birth_date")}
                                          disabled={busy} />
                                        {#if editFieldErrors.birth_date}
                                          <p class="text-[11px] font-bold text-[#ff8a8a]">{editFieldErrors.birth_date}</p>
                                        {/if}
                                      </div>

                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-mv-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Marktwert (Mio. €) <span class="text-nv-primary">*</span>
                                        </label>
                                        <div class="flex min-w-0 items-stretch gap-1.5">
                                          <input
                                            id="edit-mv-{p.player_key}"
                                            type="number"
                                            min="0.1"
                                            max="500"
                                            step="0.1"
                                            class="nv-field nv-num min-w-0 flex-1 px-2.5 py-1.5 text-sm {editFieldErrors.market_value ? 'border-nv-error!' : ''}"
                                            bind:value={editMarketValueM}
                                            oninput={() => clearEditFieldError("market_value")}
                                            disabled={busy} />
                                          <button
                                            type="button"
                                            class="nv-btn-neutral min-h-9 shrink-0 px-2.5 text-xs"
                                            onclick={estimateEditMarketValue}
                                            disabled={busy || editComputedOvr === null}>
                                            Schätzen
                                          </button>
                                        </div>
                                        {#if editFieldErrors.market_value}
                                          <p class="text-[11px] font-bold text-[#ff8a8a]">{editFieldErrors.market_value}</p>
                                        {/if}
                                      </div>

                                      <div class="min-w-0 space-y-1">
                                        <label for="edit-contract-{p.player_key}" class="block text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                          Vertrag bis <span class="text-nv-primary">*</span>
                                        </label>
                                        <input
                                          id="edit-contract-{p.player_key}"
                                          type="number"
                                          min="2027"
                                          max="2036"
                                          step="1"
                                          class="nv-field nv-num w-full min-w-0 px-2.5 py-1.5 text-sm {editFieldErrors.contract_until ? 'border-nv-error!' : ''}"
                                          bind:value={editContractUntil}
                                          oninput={() => clearEditFieldError("contract_until")}
                                          disabled={busy} />
                                        {#if editFieldErrors.contract_until}
                                          <p class="text-[11px] font-bold text-[#ff8a8a]">{editFieldErrors.contract_until}</p>
                                        {/if}
                                      </div>
                                    </div>

                                    <!-- Alle Einzelwerte / Attribute (1–99) -->
                                    <div class="space-y-3 rounded-[2px] border border-white/12 bg-[#12161b] p-2.5 lg:p-3.5">
                                      <div class="flex flex-wrap items-center justify-between gap-2">
                                        <h5 class="text-xs font-bold uppercase tracking-wider text-nv-on-dark">
                                          Einzelwerte ({positionLabel(editPosition)} · 1–99)
                                        </h5>
                                        {#if editFieldErrors.attributes}
                                          <span class="text-xs font-bold text-[#ff8a8a]">{editFieldErrors.attributes}</span>
                                        {/if}
                                      </div>

                                      <div class="grid grid-cols-1 gap-4 {editAttrSections.length > 1 ? 'xl:grid-cols-2' : ''}">
                                        {#each editAttrSections as sec (sec.title)}
                                          <div class="min-w-0 space-y-2">
                                            <div class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                                              {sec.title}
                                            </div>
                                            <div class="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:gap-2.5">
                                              {#each sec.fields as f (f.key)}
                                                {@const barVal = safeAttrBarVal(editAttrs[f.key])}
                                                <div class="min-w-0 space-y-1">
                                                  <label
                                                    for="edit-attr-{f.key}"
                                                    class="flex items-center justify-between gap-1 text-[11px] font-bold text-nv-on-dark-mute">
                                                    <span class="truncate">{f.label}</span>
                                                    <span class="nv-num shrink-0 {attrValueTextClass(barVal)}">{barVal || "–"}</span>
                                                  </label>
                                                  <input
                                                    id="edit-attr-{f.key}"
                                                    data-testid="editor-edit-attr-{f.key}"
                                                    type="number"
                                                    min="1"
                                                    max="99"
                                                    step="1"
                                                    class="nv-field nv-num w-full min-w-0 px-2.5 py-1.5 text-sm {editAttrErrors[f.key] ? 'border-nv-error!' : ''}"
                                                    aria-invalid={editAttrErrors[f.key] ? "true" : undefined}
                                                    bind:value={editAttrs[f.key]}
                                                    oninput={() => clearEditAttrError(f.key)}
                                                    disabled={busy} />
                                                  <div class="h-1 w-full overflow-hidden rounded-[1px] bg-white/10">
                                                    <div
                                                      class="h-full transition-all {attrBarClass(barVal)}"
                                                      style="width: {barVal}%">
                                                    </div>
                                                  </div>
                                                </div>
                                              {/each}
                                            </div>
                                          </div>
                                        {/each}
                                      </div>
                                    </div>

                                    <!-- Aktionen -->
                                    <div class="flex flex-wrap items-center justify-end gap-2 border-t border-white/10 pt-3">
                                      <button
                                        type="button"
                                        class="nv-btn-neutral min-h-10 px-4 text-xs"
                                        onclick={cancelEditingPlayer}
                                        disabled={busy}>
                                        Abbrechen
                                      </button>
                                      <button
                                        type="submit"
                                        class="nv-btn-primary min-h-10 px-5 text-xs"
                                        data-testid="editor-edit-save-btn"
                                        disabled={busy}>
                                        Änderungen speichern (OVR {editComputedOvr ?? "–"})
                                      </button>
                                    </div>
                                  </form>
                                </td>
                              </tr>
                            {:else if expanded}
                              <tr class="bg-black/40">
                                <td colspan="8" class="!p-2 !whitespace-normal lg:!p-3">
                                  <div class="w-full max-w-full min-w-0 space-y-2 whitespace-normal">
                                    <PlayerAttributesPanel
                                      apiId={p.api_id}
                                      name={p.name}
                                      firstName={p.first_name}
                                      lastName={p.last_name}
                                      position={p.position}
                                      overall={p.strength}
                                      attributes={p.attributes} />
                                    <div class="flex justify-end">
                                      <button
                                        type="button"
                                        class="nv-btn-outline min-h-9 px-3 text-xs"
                                        onclick={() => startEditingPlayer(p)}
                                        disabled={busy}>
                                        Einzelwerte &amp; Daten bearbeiten
                                      </button>
                                    </div>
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
