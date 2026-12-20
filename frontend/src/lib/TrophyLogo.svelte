<script lang="ts">
  import trophyLogos from "./trophyLogos.json";

  let {
    id,
    size = 32,
    framed = false,
    title = "",
  }: {
    id: string;
    size?: number;
    framed?: boolean;
    title?: string;
  } = $props();

  const base = (import.meta.env.BASE_URL || "./").replace(/\/$/, "");
  const localFile = $derived((trophyLogos as Record<string, string>)[id] ?? "");
  const localUrl = $derived(localFile ? `${base}/logos/trophies/${localFile}` : "");

  let failed = $state(false);

  $effect(() => {
    void id;
    failed = false;
  });

  const activeUrl = $derived(!failed && localUrl ? localUrl : "");
</script>

{#if activeUrl}
  {#if framed}
    <span
      class="inline-flex shrink-0 items-center justify-center rounded-[2px] border border-white/15 bg-[#141414] p-1"
      style="width:{size + 10}px;height:{size + 10}px"
      {title}>
      <img
        src={activeUrl}
        alt=""
        width={size}
        height={size}
        loading="lazy"
        onerror={() => (failed = true)}
        class="object-contain drop-shadow-[0_2px_5px_rgba(0,0,0,0.7)]"
        style="width:{size}px;height:{size}px" />
    </span>
  {:else}
    <img
      src={activeUrl}
      alt=""
      width={size}
      height={size}
      {title}
      loading="lazy"
      onerror={() => (failed = true)}
      class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_2px_6px_rgba(0,0,0,0.7)]"
      style="width:{size}px;height:{size}px" />
  {/if}
{/if}
