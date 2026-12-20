<script lang="ts">
  import {
    dlcRevision,
    getPlayerFaceUrl,
    getPlayerFaceUrlSync,
    playerFacesInstalled,
    resolvePlayerFmUid,
  } from "./dlc";
  import playerCartoons from "./playerCartoons.json";
  import tournamentPlayerImages from "./tournamentPlayerImages.json";

  let {
    apiId = null,
    imageKey = null,
    born = null,
    name,
    size = 26,
    variant = "badge",
    width,
    height,
    class: className = "",
  }: {
    apiId?: string | null;
    imageKey?: string | null;
    born?: string | null;
    name: string;
    size?: number;
    variant?: "badge" | "card";
    width?: number;
    height?: number;
    class?: string;
  } = $props();

  const cartoons = playerCartoons as Record<string, string>;
  const tournamentImages = tournamentPlayerImages as Record<string, string>;

  /** Garantiert für die große Detailansicht stets die volle TheSportsDB-Originalauflösung. */
  function toHighResCartoonUrl(raw: string): string {
    return raw.replace(/\/(tiny|small|medium|preview)$/i, "");
  }

  // 1. Optionales FM27-HD-Spielerbilder-DLC (hat Vorrang, sobald installiert)
  const fmUid = $derived(imageKey ? null : resolvePlayerFmUid(apiId, name, born));
  const syncDlcUrl = $derived(getPlayerFaceUrlSync(fmUid, $playerFacesInstalled, $dlcRevision));
  let asyncDlcUrl = $state<string | null>(null);

  $effect(() => {
    const installed = $playerFacesInstalled;
    const uid = fmUid;
    const _rev = $dlcRevision;
    if (!installed || !uid || syncDlcUrl) {
      asyncDlcUrl = null;
      return;
    }
    let cancelled = false;
    getPlayerFaceUrl(uid).then((u) => {
      if (!cancelled) asyncDlcUrl = u;
    });
    return () => {
      cancelled = true;
    };
  });

  const dlcUrl = $derived(syncDlcUrl || asyncDlcUrl || "");

  // 2. Bisheriger Standard-Fallback (TheSportsDB-Cartoon / historisches Turnier-Porträt)
  const rawFallbackUrl = $derived(
    (imageKey ? (tournamentImages[imageKey] ?? "") : "") || (apiId ? (cartoons[apiId] ?? "") : ""),
  );
  const fallbackUrl = $derived(
    rawFallbackUrl
      ? variant === "card" && rawFallbackUrl.includes("thesportsdb.com")
        ? toHighResCartoonUrl(rawFallbackUrl)
        : rawFallbackUrl
      : "",
  );

  let failedDlcUrl = $state<string | null>(null);
  let failedFallbackUrl = $state<string | null>(null);

  const usingDlc = $derived(Boolean(dlcUrl) && failedDlcUrl !== dlcUrl);
  const url = $derived(usingDlc ? dlcUrl : fallbackUrl);
  const isPhotoPortrait = $derived(!usingDlc && url.includes("wikimedia.org"));
  const showImage = $derived(
    usingDlc ? true : Boolean(fallbackUrl) && failedFallbackUrl !== fallbackUrl,
  );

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
  const cardStyle = $derived(
    [width ? `width:${width}px` : "", height ? `height:${height}px` : ""].filter(Boolean).join(";"),
  );

  function markCurrentFailed() {
    if (usingDlc) {
      failedDlcUrl = dlcUrl;
    } else {
      failedFallbackUrl = fallbackUrl;
    }
  }

  function handleLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    // Service-Worker-Offline-Fallback liefert ein 1x1-SVG -> sauber auf Fallback / Initialen umschalten.
    if (img.naturalWidth <= 1 || img.naturalHeight <= 1) {
      markCurrentFailed();
    }
  }
</script>

{#if variant === "card"}
  <div
    class="relative flex shrink-0 items-end justify-center overflow-hidden rounded-[2px] border border-white/10 bg-[#111111] px-2 pt-2.5 pb-0 select-none {className}"
    style={cardStyle || undefined}
    title={name}
    data-avatar-variant="card"
    data-avatar-source={usingDlc ? "fm27-dlc" : showImage ? "fallback" : "initials"}>
    {#if showImage}
      <img
        src={url}
        alt={name}
        loading="eager"
        decoding="async"
        class="h-full w-full {isPhotoPortrait ? 'object-cover object-top' : 'object-contain object-bottom'}"
        onload={handleLoad}
        onerror={markCurrentFailed} />
    {:else}
      <div class="flex h-full w-full flex-col items-center justify-center gap-2 pb-2.5 text-center">
        <span
          class="flex size-16 items-center justify-center rounded-[2px] border border-white/12 bg-[#1a1a1a] text-2xl font-bold leading-none tracking-tight text-nv-ash">
          {initials}
        </span>
        <span class="text-[10px] font-bold uppercase tracking-wider text-nv-stone">Kein Porträt</span>
      </div>
    {/if}
  </div>
{:else}
  <span
    class="inline-flex shrink-0 items-center justify-center overflow-hidden rounded-[2px] border border-white/10 bg-[#111111] align-middle select-none {className}"
    style="width:{width ?? size}px;height:{height ?? size}px"
    title={name}
    aria-hidden="true"
    data-avatar-source={usingDlc ? "fm27-dlc" : showImage ? "fallback" : "initials"}>
    {#if showImage}
      <img
        src={url}
        alt=""
        width={width ?? size}
        height={height ?? size}
        loading="lazy"
        decoding="async"
        class="size-full {isPhotoPortrait ? 'object-cover object-top' : 'object-contain object-bottom'}"
        onload={handleLoad}
        onerror={markCurrentFailed} />
    {:else}
      <span
        class="font-bold leading-none tracking-tight text-nv-ash"
        style="font-size:{fontSize}px">
        {initials}
      </span>
    {/if}
  </span>
{/if}
