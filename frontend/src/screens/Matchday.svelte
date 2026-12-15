<script lang="ts">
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

<div class="row">
  <select bind:value={leagueId}>
    <option value="">Alle Wettbewerbe</option>
    {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
    {#each overview.competitions as c}<option value={c.id}>{c.name}</option>{/each}
  </select>
  <button onclick={finish} disabled={overview.season_over}>Spieltag abschließen (Rest simulieren)</button>
</div>
{#if message}<p class="ok">{message}</p>{/if}
{#if error}<p class="err">{error}</p>{/if}

{#if overview.season_over}
  <p>Die Saison ist beendet.</p>
{:else}
  <div class="grid">
    <section class="card">
      <h2>{overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`} <span class="muted">{overview.current_step?.date ?? ""}</span> – Spiel wählen</h2>
      <table>
        <tbody>
          {#each matches as m}
            <tr class:sel={selected?.id === m.id}>
              <td class="muted">{compName(m.league_id)}{m.round_name ? ` · ${m.round_name}` : ""}</td>
              <td class="l">{m.home_name}</td>
              <td>{m.status === "played" ? `${m.home_goals}:${m.away_goals}` : "–:–"}</td>
              <td class="l">{m.away_name}</td>
              <td>
                {#if m.status === "scheduled"}
                  <button onclick={() => select(m)}>Ticker</button>
                {:else if m.manual}<span class="ok">Ticker</span>{:else}<span class="muted">sim</span>{/if}
              </td>
            </tr>
          {:else}
            <tr><td class="muted">Keine Spiele in diesem Schritt.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>

    {#if selected}
      <section class="card">
        <h2>{selected.home_name} {score[0]}:{score[1]} {selected.away_name}</h2>
        <div class="row">
          <input type="number" min="0" max="130" bind:value={minute} style="width:4rem" />'
          <select bind:value={side}>
            <option value="home">{selected.home_name}</option>
            <option value="away">{selected.away_name}</option>
          </select>
          <select bind:value={type}>
            <option value="goal">Tor</option>
            <option value="yellow_card">Gelbe Karte</option>
            <option value="red_card">Rote Karte</option>
            <option value="substitution">Wechsel</option>
            <option value="injury">Verletzung</option>
            <option value="penalty_missed">Elfmeter verschossen</option>
          </select>
        </div>
        <div class="row">
          <select bind:value={p1}>
            <option value={null}>{type === "goal" ? "Torschütze" : type === "substitution" ? "Raus" : "Spieler"}</option>
            {#each players as p}<option value={p.id}>{p.name} ({p.position})</option>{/each}
          </select>
          {#if (type === "goal" && !ownGoal) || type === "substitution"}
            <select bind:value={p2}>
              <option value={null}>{type === "goal" ? "Vorlage (optional)" : "Rein"}</option>
              {#each players.filter((p) => p.id !== p1) as p}<option value={p.id}>{p.name} ({p.position})</option>{/each}
            </select>
          {/if}
          {#if type === "goal"}
            <label><input type="checkbox" bind:checked={penalty} /> Elfmeter</label>
            <label><input type="checkbox" bind:checked={ownGoal} /> Eigentor</label>
          {/if}
          <button onclick={addEvent}>Hinzufügen</button>
        </div>
        {#if selected.knockout && score[0] === score[1]}
          <div class="row">
            <span class="muted">K.o.-Spiel, Remis: wer kommt weiter?</span>
            <select bind:value={winnerId}>
              <option value={null}>automatisch (Elfmeterschießen)</option>
              <option value={selected.home_id}>{selected.home_name}</option>
              <option value={selected.away_id}>{selected.away_name}</option>
            </select>
          </div>
        {/if}
        <ul>
          {#each events as e, i}
            <li>{e.minute}' {e.club_id === selected.home_id ? selected.home_name : selected.away_name} – {describe(e)}
              <button class="link" onclick={() => (events = events.filter((_, j) => j !== i))}>entfernen</button></li>
          {/each}
        </ul>
        <button onclick={save}>Ergebnis speichern</button>
      </section>
    {/if}
  </div>
{/if}
