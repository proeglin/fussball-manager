<script lang="ts">
  import playerCartoons from "./playerCartoons.json";

  let {
    apiId = null,
    name,
    size = 26,
  }: {
    apiId?: string | null;
    name: string;
    size?: number;
  } = $props();

  const cartoons = playerCartoons as Record<string, string>;
  const url = $derived(apiId ? (cartoons[apiId] ?? "") : "");

  let failedUrl = $state<string | null>(null);
  const showImage = $derived(Boolean(url) && failedUrl !== url);

  function computeInitials(raw: string): string {
    const cleaned = raw.trim().replace(/\s+/g, " ");
    if (!cleaned) return "??";
    const parts = cleaned.split(" ").filter((p) => /[A-Za-zÀ-ÖØ-öø-ÿ0-9]/.test(p));
    if (parts.length >= 2) {
      const first = parts[0].replace(/^[^A-Za-zÀ-ÖØ-öø-ÿ0-9]+/, "").charAt(0);
      const last = parts[parts.length - 1].replace(/^[^A-Za-zÀ-ÖØ-öø-ÿ0-9]+/, "").charAt(0);
      return `${first}${last}`.toUpperCase();
    }
    const single = (parts[0] ?? cleaned).replace(/[^A-Za-zÀ-ÖØ-öø-ÿ0-9]/g, "");
    return single.slice(0, 2).toUpperCase() || "??";
  }

  const initials = $derived(computeInitials(name));
  const fontSize = $derived(Math.max(9, Math.round(size * 0.36)));

  function handleLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    // Service-Worker-Offline-Fallback liefert ein 1x1-SVG -> sauber auf Initialen-Badge umschalten.
    if (img.naturalWidth <= 1 || img.naturalHeight <= 1) {
      failedUrl = url;
    }
  }
</script>

<span
  class="inline-flex shrink-0 items-center justify-center overflow-hidden rounded-[2px] border border-white/10 bg-[#111111] align-middle select-none"
  style="width:{size}px;height:{size}px"
  title={name}
  aria-hidden="true">
  {#if showImage}
    <img
      src={url}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      class="size-full object-contain object-bottom"
      onload={handleLoad}
      onerror={() => (failedUrl = url)} />
  {:else}
    <span
      class="font-bold leading-none tracking-tight text-nv-ash"
      style="font-size:{fontSize}px">
      {initials}
    </span>
  {/if}
</span>
