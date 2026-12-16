<script lang="ts">
  import logos from "./logos.json";

  let { id, size = 32, framed = false }: { id: string; size?: number; framed?: boolean } = $props();
  const url = $derived((logos.competitions as Record<string, string>)[id] ?? "");
  // Logos with white artwork need a dark backing plate instead of white.
  const DARK_FRAME_IDS = new Set([
    "champions-league",
    "europa-league",
    "eredivisie",
    "superliga",
    "primeira-liga",
  ]);
  const frameClass = $derived(
    DARK_FRAME_IDS.has(id)
      ? "bg-[#111111] border border-white/20"
      : "bg-white/95"
  );
</script>

{#if url}
  {#if framed}
    <span
      class="inline-flex shrink-0 items-center justify-center rounded-[2px] p-1 {frameClass}"
      style="width:{size + 8}px;height:{size + 8}px">
      <img
        src={url}
        alt=""
        width={size}
        height={size}
        loading="lazy"
        class="object-contain"
        style="width:{size}px;height:{size}px" />
    </span>
  {:else}
    <img
      src={url}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_0_1.5px_rgba(255,255,255,0.5)]"
      style="width:{size}px;height:{size}px" />
  {/if}
{/if}
