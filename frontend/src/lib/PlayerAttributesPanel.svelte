<script lang="ts">
  import type { PlayerAttributes, PlayerDevelopmentDelta, Position } from "./api/types";
  import { eurSigned } from "./format";
  import {
    attrBarClass,
    attributeSectionsForKind,
    attrValueTextClass,
    getAttrValue,
  } from "./attributes";
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import { positionBadgeClass, positionLabel } from "./positions";

  let {
    apiId = null,
    imageKey = null,
    name,
    firstName = "",
    lastName = "",
    position,
    overall,
    attributes,
    lastDevelopment = null,
  }: {
    apiId?: string | null;
    imageKey?: string | null;
    name: string;
    firstName?: string;
    lastName?: string;
    position: Position;
    overall: number;
    attributes?: PlayerAttributes;
    lastDevelopment?: PlayerDevelopmentDelta | null;
  } = $props();

  const sections = $derived(attributes ? attributeSectionsForKind(attributes.kind) : []);
  const isStageName = $derived(!firstName && Boolean(lastName));
</script>

{#if attributes}
  <div
    class="relative w-full max-w-full min-w-0 overflow-hidden rounded-[2px] border border-white/15 bg-[#0d0d0d] p-3.5 whitespace-normal text-nv-on-dark">
    <span class="absolute top-0 left-0 size-2 bg-nv-primary" aria-hidden="true"></span>
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-white/10 pb-2.5">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <span class="nv-badge {positionBadgeClass(position)}">{position}</span>
        <span class="truncate text-sm font-bold text-nv-on-dark">{name}</span>
        <span class="text-xs text-nv-ash">{positionLabel(position)}</span>
        {#if isStageName}
          <span class="nv-badge border border-white/15 bg-[#1a1a1a] text-[10px] text-nv-ash">
            Künstlername
          </span>
        {/if}
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <span class="text-xs font-bold uppercase tracking-wider text-nv-ash">Gesamtwert</span>
        <span class="nv-badge nv-num bg-nv-primary px-2.5 py-1 text-sm font-bold text-nv-on-primary">
          {overall}
        </span>
        {#if lastDevelopment && lastDevelopment.delta !== 0}
          <span
            class="nv-badge nv-num text-xs font-bold {lastDevelopment.delta > 0
              ? 'border border-nv-primary/60 bg-nv-primary/20 text-nv-accent-green-pale'
              : 'border border-nv-error/70 bg-nv-error/20 text-red-300'}">
            {lastDevelopment.delta > 0 ? `+${lastDevelopment.delta}` : lastDevelopment.delta}
          </span>
        {/if}
      </div>
    </div>

    {#if lastDevelopment && lastDevelopment.delta !== 0}
      {@const mvDiff = lastDevelopment.new_market_value - lastDevelopment.old_market_value}
      <div
        class="mb-3 flex flex-wrap items-center justify-between gap-2 rounded-[2px] border px-2.5 py-1.5 text-xs {lastDevelopment.delta > 0
          ? 'border-nv-primary/40 bg-nv-primary/10'
          : 'border-nv-error/50 bg-nv-error/10'}">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="font-bold uppercase tracking-wider text-nv-ash">
            {lastDevelopment.phase === "winter" ? "Winter-Update" : "Saisonabschluss"}:
          </span>
          <span class="font-semibold text-nv-on-dark">{lastDevelopment.reason}</span>
        </div>
        <div class="nv-num flex items-center gap-2">
          <span class="text-nv-on-dark-mute">
            OVR {lastDevelopment.old_overall} → <strong class="text-nv-on-dark">{lastDevelopment.new_overall}</strong>
          </span>
          {#if mvDiff !== 0}
            <span class={mvDiff > 0 ? "font-semibold text-nv-accent-green-pale" : "font-semibold text-red-300"}>
              ({eurSigned(mvDiff)})
            </span>
          {/if}
        </div>
      </div>
    {/if}

    <div
      class="grid min-w-0 grid-cols-1 items-stretch gap-4 sm:grid-cols-[152px_minmax(0,1fr)] lg:grid-cols-[160px_minmax(0,1fr)]">
      <div class="mx-auto w-[152px] min-w-0 sm:mx-0 sm:w-full">
        <PlayerAvatar
          variant="card"
          {apiId}
          {imageKey}
          {name}
          class="h-[184px] w-full sm:h-full sm:min-h-[188px]" />
      </div>

      <div
        class="grid min-w-0 grid-cols-1 gap-4 {sections.length > 1
          ? 'md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]'
          : ''}">
        {#each sections as sec (sec.title)}
          <div class="min-w-0 space-y-2">
            <h4 class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">{sec.title}</h4>
            <div class="space-y-1.5">
              {#each sec.fields as field (field.key)}
                {@const val = getAttrValue(attributes, field.key)}
                <div class="grid min-w-0 grid-cols-[minmax(0,1fr)_2.25rem] items-center gap-2.5">
                  <div class="min-w-0">
                    <div class="mb-0.5 flex items-center justify-between gap-2 text-xs">
                      <span class="truncate text-nv-on-dark-mute">{field.label}</span>
                    </div>
                    <div class="h-1.5 w-full overflow-hidden rounded-[1px] bg-white/10">
                      <div
                        class="h-full transition-all {attrBarClass(val)}"
                        style="width: {Math.max(2, Math.min(100, val))}%">
                      </div>
                    </div>
                  </div>
                  <span class="nv-num text-right text-sm font-bold {attrValueTextClass(val)}">
                    {val}
                  </span>
                </div>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </div>
  </div>
{:else}
  <p class="text-xs text-nv-ash">Keine Detailwerte verfügbar.</p>
{/if}
