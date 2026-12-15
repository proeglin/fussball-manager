<script lang="ts">
  import Logo from "../lib/Logo.svelte";
  import { api, type MatchEvent, type MatchView, type Overview, type Player, type Squad } from "../lib/api";

  let { overview, onchange }: { overview: Overview; onchange: () => void } = $props();

  // "" = alle Wettbewerbe des aktuellen Kalenderschritts
  let leagueId = $state("");
  let winnerId = $state<number | null>(null);
  const compName = (id: string) =>
    overview.leagues.find((l) => l.id === id)?.name ?? overview.competitions.find((c) => c.id === id)?.name ?? id;
  let matches = $state<MatchView[]>([]);
  let selected = $state<MatchView | null>(null);
  let squads = $state<Record<number, Squad>>({});
  let events = $state<MatchEvent[]>([]);
  let message = $state("");
  let error = $state("");

  // Ticker-Formular
  let minute = $state(1);
  let side = $state<"home" | "away">("home");
  let type = $state<MatchEvent["type"]>("goal");
  let p1 = $state<number | null>(null);
  let p2 = $state<number | null>(null);
  let penalty = $state(false);
  let ownGoal = $state(false);

  const clubId = $derived(selected ? (side === "home" ? selected.home_id : selected.away_id) : 0);
  const players = $derived<Player[]>(squads[clubId]?.players ?? []);
  const nameOf = (id: number) =>
    Object.values(squads).flatMap((s) => s.players).find((p) => p.id === id)?.name ?? `#${id}`;
  const score = $derived.by(() => {
    if (!selected) return [0, 0];
    let h = 0, a = 0;
    for (const e of events) {
      if (e.type !== "goal") continue;
      const forHome = (e.club_id === selected.home_id) !== !!e.own_goal;
      forHome ? h++ : a++;
    }
    return [h, a];
  });

  async function load() {
    try {
      matches = await api.matchday(leagueId || undefined);
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    leagueId;
    overview.current_matchday;
    selected = null;
    load();
  });

  async function select(m: MatchView) {
    if (m.status === "played") return;
    selected = m;
    events = [];
    message = error = "";
    p1 = p2 = null;
    winnerId = null;
    for (const id of [m.home_id, m.away_id]) squads[id] ??= await api.squad(id);
  }

  function addEvent() {
    if (!selected || p1 == null) return (error = "Spieler wählen");
    error = "";
    const base = { minute, club_id: clubId };
    let e: MatchEvent;
    if (type === "goal") e = { ...base, type, scorer: p1, assist: ownGoal ? null : p2, penalty, own_goal: ownGoal };
    else if (type === "substitution") {
      if (p2 == null) return (error = "Einzuwechselnden Spieler wählen");
      e = { ...base, type, player_out: p1, player_in: p2 };
    } else e = { ...base, type, player: p1 } as MatchEvent;
    events = [...events, e].sort((a, b) => a.minute - b.minute);
    p1 = p2 = null;
  }

  async function save() {
    if (!selected) return;
    try {
      const r = await api.submitMatch(selected.id, events, winnerId ?? undefined);
      message = `${selected.home_name} ${r.home_goals}:${r.away_goals} ${selected.away_name} gespeichert`;
      selected = null;
      await load();
    } catch (e) {
      error = String(e);
    }
  }

  async function finish() {
    try {
      const s = await api.finishMatchday();
      message = `Schritt ${s.finished_matchday} abgeschlossen, ${s.simulated} Spiele simuliert.`;
      selected = null;
      onchange();
    } catch (e) {
      error = String(e);
    }
  }

  const eventTypes: [MatchEvent["type"], string, string][] = [
    ["goal", "⚽", "Tor"],
    ["yellow_card", "🟨", "Gelbe Karte"],
    ["red_card", "🟥", "Rote Karte"],
    ["substitution", "🔄", "Wechsel"],
    ["injury", "🩹", "Verletzung"],
    ["penalty_missed", "❌", "Elfmeter verschossen"],
  ];
  const quickMinutes = [1, 15, 30, 45, 60, 75, 90];
  const setMinute = (m: number) => (minute = Math.min(130, Math.max(0, m)));

  const describe = (e: MatchEvent) => {
    switch (e.type) {
      case "goal": return `Tor${e.own_goal ? " (Eigentor)" : e.penalty ? " (Elfmeter)" : ""}: ${nameOf(e.scorer)}${e.assist ? ` · Vorlage ${nameOf(e.assist)}` : ""}`;
      case "substitution": return `Wechsel: ${nameOf(e.player_out)} → ${nameOf(e.player_in)}`;
      case "yellow_card": return `Gelbe Karte: ${nameOf(e.player)}`;
      case "red_card": return `Rote Karte: ${nameOf(e.player)}`;
      case "injury": return `Verletzung: ${nameOf(e.player)}`;
      case "penalty_missed": return `Elfmeter verschossen: ${nameOf(e.player)}`;
    }
  };
</script>

<div class="mb-4 flex flex-wrap items-center gap-3">
  <select class="select touch w-full md:w-auto md:min-w-72" bind:value={leagueId} aria-label="Wettbewerb filtern">
    <option value="">Alle Wettbewerbe</option>
    {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
    {#each overview.competitions as c}<option value={c.id}>{c.name}</option>{/each}
  </select>
  <button class="btn touch preset-filled-primary-500 w-full md:ml-auto md:w-auto" onclick={finish} disabled={overview.season_over}>
    Spieltag abschließen (Rest simulieren)
  </button>
</div>
{#if message}<p class="card preset-filled-success-500 mb-4 p-4">{message}</p>{/if}
{#if error}<p class="card preset-filled-error-500 mb-4 p-4">{error}</p>{/if}

{#if overview.season_over}
  <p class="card preset-filled-surface-100-900 p-4">Die Saison ist beendet.</p>
{:else}
  <div class="grid items-start gap-4 lg:grid-cols-2">
    <section class="card preset-filled-surface-100-900 p-4">
      <h2 class="h5 mb-3 font-bold">
        {overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`}
        <span class="text-surface-700-300 text-sm font-normal">{overview.current_step?.date ?? ""}</span> – Spiel wählen
      </h2>
      <ul class="scroll-y max-h-[70vh] space-y-2">
        {#each matches as m}
          <li>
            <button
              class="card touch flex w-full items-center gap-3 p-3 text-left {selected?.id === m.id ? 'preset-filled-primary-500' : 'preset-tonal'}"
              disabled={m.status !== "scheduled"}
              onclick={() => select(m)}>
              <span class="min-w-0 flex-1">
                <span class="block truncate text-xs opacity-70">{compName(m.league_id)}{m.round_name ? ` · ${m.round_name}` : ""}</span>
                <span class="flex items-center gap-1.5 font-semibold"><Logo name={m.home_name} size={18} /><span class="truncate">{m.home_name}</span><span class="opacity-60">–</span><span class="truncate">{m.away_name}</span><Logo name={m.away_name} size={18} /></span>
              </span>
              <span class="badge preset-filled-surface-500 font-bold">{m.status === "played" ? `${m.home_goals}:${m.away_goals}` : "–:–"}</span>
              {#if m.status === "scheduled"}
                <span class="badge preset-filled-primary-500">Ticker</span>
              {:else if m.manual}
                <span class="badge preset-filled-success-500">Ticker</span>
              {:else}
                <span class="badge preset-tonal">sim</span>
              {/if}
            </button>
          </li>
        {:else}
          <li class="text-surface-700-300">Keine Spiele in diesem Schritt.</li>
        {/each}
      </ul>
    </section>

    {#if selected}
      <section class="card preset-filled-surface-100-900 space-y-4 p-4">
        <h2 class="h4 flex items-center justify-center gap-2 text-center font-bold"><Logo name={selected.home_name} size={32} />{selected.home_name} <span class="badge preset-filled-primary-500 text-xl">{score[0]}:{score[1]}</span> {selected.away_name}<Logo name={selected.away_name} size={32} /></h2>

        <div>
          <span class="text-surface-700-300 mb-1 block text-sm">Minute</span>
          <div class="flex items-center gap-2">
            <button class="btn-icon touch preset-tonal text-xl" aria-label="Minute zurück" onclick={() => setMinute(minute - 1)}>−</button>
            <input class="input touch w-20 text-center text-xl" type="number" inputmode="numeric" min="0" max="130" bind:value={minute} aria-label="Minute" />
            <button class="btn-icon touch preset-tonal text-xl" aria-label="Minute vor" onclick={() => setMinute(minute + 1)}>+</button>
            <span class="text-lg">'</span>
          </div>
          <div class="scroll-x mt-2">
            <div class="flex w-max gap-2">
              {#each quickMinutes as q}
                <button class="btn touch {minute === q ? 'preset-filled-primary-500' : 'preset-tonal'}" onclick={() => setMinute(q)}>{q}'</button>
              {/each}
            </div>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-2">
          <button class="btn touch {side === 'home' ? 'preset-filled-primary-500' : 'preset-tonal'}" onclick={() => (side = "home")}>{selected.home_name}</button>
          <button class="btn touch {side === 'away' ? 'preset-filled-primary-500' : 'preset-tonal'}" onclick={() => (side = "away")}>{selected.away_name}</button>
        </div>

        <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
          {#each eventTypes as [t, icon, label]}
            <button
              class="btn touch h-16 flex-col !gap-1 {type === t ? 'preset-filled-primary-500' : 'preset-tonal'}"
              aria-pressed={type === t}
              onclick={() => (type = t)}>
              <span class="text-2xl leading-none">{icon}</span>
              <span class="text-xs leading-none">{label}</span>
            </button>
          {/each}
        </div>

        <div class="grid gap-2 sm:grid-cols-2">
          <select class="select touch" bind:value={p1} aria-label="Spieler">
            <option value={null}>{type === "goal" ? "Torschütze" : type === "substitution" ? "Raus" : "Spieler"}</option>
            {#each players as p}<option value={p.id}>{p.name} ({p.position})</option>{/each}
          </select>
          {#if (type === "goal" && !ownGoal) || type === "substitution"}
            <select class="select touch" bind:value={p2} aria-label="Zweiter Spieler">
              <option value={null}>{type === "goal" ? "Vorlage (optional)" : "Rein"}</option>
              {#each players.filter((p) => p.id !== p1) as p}<option value={p.id}>{p.name} ({p.position})</option>{/each}
            </select>
          {/if}
        </div>
        {#if type === "goal"}
          <div class="flex flex-wrap gap-4">
            <label class="touch flex items-center gap-2"><input class="checkbox size-6" type="checkbox" bind:checked={penalty} /> Elfmeter</label>
            <label class="touch flex items-center gap-2"><input class="checkbox size-6" type="checkbox" bind:checked={ownGoal} /> Eigentor</label>
          </div>
        {/if}
        <button class="btn touch preset-filled-secondary-500 w-full" onclick={addEvent}>Ereignis hinzufügen</button>

        {#if selected.knockout && score[0] === score[1]}
          <div class="card preset-tonal space-y-2 p-3">
            <span class="text-sm">K.o.-Spiel, Remis: wer kommt weiter?</span>
            <select class="select touch" bind:value={winnerId}>
              <option value={null}>automatisch (Elfmeterschießen)</option>
              <option value={selected.home_id}>{selected.home_name}</option>
              <option value={selected.away_id}>{selected.away_name}</option>
            </select>
          </div>
        {/if}

        <ul class="divide-surface-300-700 divide-y">
          {#each events as e, i}
            <li class="flex items-center gap-2 py-1">
              <span class="badge preset-tonal">{e.minute}'</span>
              <span class="flex-1">{e.club_id === selected.home_id ? selected.home_name : selected.away_name} – {describe(e)}</span>
              <button class="btn touch preset-tonal-error" aria-label="Ereignis entfernen" onclick={() => (events = events.filter((_, j) => j !== i))}>entfernen</button>
            </li>
          {/each}
        </ul>
        <button class="btn touch preset-filled-primary-500 w-full" onclick={save}>Ergebnis speichern</button>
      </section>
    {/if}
  </div>
{/if}
