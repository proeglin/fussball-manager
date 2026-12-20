<script lang="ts">
  import clubLogos from "./clubLogos.json";
  import logos from "./logos.json";

  let { name, size = 24 }: { name: string; size?: number } = $props();

  const base = (import.meta.env.BASE_URL || "./").replace(/\/$/, "");
  const localFile = $derived((clubLogos as Record<string, string>)[name] ?? "");
  const localUrl = $derived(localFile ? `${base}/logos/clubs/${localFile}` : "");
  const remoteUrl = $derived((logos.clubs as Record<string, string>)[name] ?? "");

  // 0 = local HD FM27 PNG, 1 = remote fallback URL, 2 = initials badge
  let fallbackStage = $state(0);

  $effect(() => {
    void name;
    fallbackStage = 0;
  });

  const activeUrl = $derived.by(() => {
    if (fallbackStage === 0 && localUrl) return localUrl;
    if (fallbackStage <= 1 && remoteUrl) return remoteUrl;
    return "";
  });

  const initials = $derived.by(() => {
    const parts = name
      .replace(/[^A-Za-z0-9ÄÖÜäöüß\s]/g, " ")
      .trim()
      .split(/\s+/)
      .filter(Boolean);
    if (parts.length === 0) return "?";
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
  });

  function handleError() {
    if (fallbackStage === 0 && localUrl && remoteUrl) {
      fallbackStage = 1;
    } else {
      fallbackStage = 2;
    }
  }
</script>

{#if activeUrl}
  <img
    src={activeUrl}
    alt=""
    width={size}
    height={size}
    loading="lazy"
    onerror={handleError}
    class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_0_1.5px_rgba(255,255,255,0.45)]"
    style="width:{size}px;height:{size}px" />
{:else}
  <span
    aria-hidden="true"
    class="inline-flex shrink-0 items-center justify-center rounded-[2px] border border-white/15 bg-[#1a1a1a] font-mono font-semibold text-white/75 select-none align-middle"
    style="width:{size}px;height:{size}px;font-size:{Math.max(8, Math.round(size * 0.4))}px;line-height:1">
    {initials}
  </span>
{/if}
