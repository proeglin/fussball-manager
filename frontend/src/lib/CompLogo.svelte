<script lang="ts">
  import logos from "./logos.json";
  import trophyLogos from "./trophyLogos.json";

  let { id, size = 32, framed = false }: { id: string; size?: number; framed?: boolean } = $props();
  const base = (import.meta.env.BASE_URL || "./").replace(/\/$/, "");
  const remoteUrl = $derived((logos.competitions as Record<string, string>)[id] ?? "");
  const hasCompLogo = $derived(
    Boolean(remoteUrl) || Boolean((trophyLogos as Record<string, string>)[id]),
  );
  const localUrl = $derived(hasCompLogo ? `${base}/logos/competitions/${id}.png` : "");

  // 0 = local HD FM27 PNG, 1 = remote fallback URL, 2 = monogram badge
  let fallbackStage = $state(0);

  $effect(() => {
    void id;
    fallbackStage = 0;
  });

  const url = $derived.by(() => {
    if (fallbackStage === 0 && localUrl) return localUrl;
    if (fallbackStage <= 1 && remoteUrl) return remoteUrl;
    return "";
  });

  function handleError() {
    if (fallbackStage === 0 && localUrl && remoteUrl) {
      fallbackStage = 1;
    } else {
      fallbackStage = 2;
    }
  }

  // Logos with white artwork or white wordmarks need a dark backing plate instead of white.
  // Scottish Premiership has dark navy artwork ("William HILL" + lion) and stays on white/95.
  const DARK_FRAME_IDS = new Set([
    "bundesliga",
    "bundesliga2",
    "ligue-1",
    "eliteserien",
    "champions-league",
    "europa-league",
    "eredivisie",
    "superliga",
    "primeira-liga",
    "pro-league",
    "chance-liga",
    "super-league-1",
    "austrian-bundesliga",
    "ekstraklasa",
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
        onerror={handleError}
        class="object-contain"
        style="width:{size}px;height:{size}px" />
    </span>
  {:else}
    <img
      src={url}
      alt=""
      width={size}
      height={size}
      onerror={handleError}
      class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_0_1.5px_rgba(255,255,255,0.5)]"
      style="width:{size}px;height:{size}px" />
  {/if}
{:else}
  <span
    aria-hidden="true"
    class="inline-flex shrink-0 items-center justify-center rounded-[2px] border border-white/15 bg-[#1a1a1a] font-mono font-semibold text-white/75 select-none align-middle"
    style="width:{size}px;height:{size}px;font-size:{Math.max(9, Math.round(size * 0.36))}px;line-height:1">
    {id.slice(0, 2).toUpperCase()}
  </span>
{/if}
