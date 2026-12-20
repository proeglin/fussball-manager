<script lang="ts">
  import {
    clubKitsInstalled,
    dlcRevision,
    getClubKitUrl,
    getClubKitUrlSync,
    type KitVariant,
  } from "./dlc";

  let {
    clubName,
    variant,
    size = 44,
    label = "",
    class: className = "",
  }: {
    clubName: string;
    variant: KitVariant;
    size?: number;
    label?: string;
    class?: string;
  } = $props();

  const syncUrl = $derived(getClubKitUrlSync(clubName, variant, $clubKitsInstalled, $dlcRevision));
  let asyncUrl = $state<string | null>(null);
  let failedUrl = $state<string | null>(null);

  $effect(() => {
    const installed = $clubKitsInstalled;
    const name = clubName;
    const v = variant;
    const _rev = $dlcRevision;
    if (!installed || !name || syncUrl) {
      asyncUrl = null;
      return;
    }
    let cancelled = false;
    getClubKitUrl(name, v).then((u) => {
      if (!cancelled) asyncUrl = u;
    });
    return () => {
      cancelled = true;
    };
  });

  const url = $derived(syncUrl || asyncUrl || "");
  const visible = $derived(Boolean(url) && failedUrl !== url);
  const variantText = $derived(variant === "home" ? "Heimtrikot" : "Auswärtstrikot");

  function handleError() {
    if (url) failedUrl = url;
  }

  function handleLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    if (img.naturalWidth <= 1 || img.naturalHeight <= 1) {
      handleError();
    }
  }
</script>

{#if visible}
  {#if label}
    <figure
      class="inline-flex shrink-0 flex-col items-center gap-0.5 rounded-[2px] border border-white/10 bg-[#181818]/90 px-2 py-1 select-none {className}"
      title="{clubName} – {variantText}"
      data-testid="club-kit-{variant}"
      data-kit-variant={variant}>
      <img
        src={url}
        alt="{clubName} {variantText}"
        width={size}
        height={size}
        loading="lazy"
        decoding="async"
        class="object-contain drop-shadow-[0_1px_3px_rgba(0,0,0,0.65)]"
        style="width:{size}px;height:{size}px"
        onload={handleLoad}
        onerror={handleError} />
      <figcaption class="text-[9px] font-bold uppercase tracking-wider text-nv-ash leading-none">
        {label}
      </figcaption>
    </figure>
  {:else}
    <img
      src={url}
      alt="{clubName} {variantText}"
      title="{clubName} – {variantText}"
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      data-testid="club-kit-{variant}"
      data-kit-variant={variant}
      class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_1px_3px_rgba(0,0,0,0.65)] select-none {className}"
      style="width:{size}px;height:{size}px"
      onload={handleLoad}
      onerror={handleError} />
  {/if}
{/if}
