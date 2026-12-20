<script lang="ts">
  import nationLogos from "./nationLogos.json";

  let {
    code,
    name = "",
    size = 22,
    framed = false,
  }: {
    code: string;
    name?: string;
    size?: number;
    framed?: boolean;
  } = $props();

  const base = (import.meta.env.BASE_URL || "./").replace(/\/$/, "");
  const normalizedCode = $derived(code.trim().toUpperCase());
  const localFile = $derived((nationLogos as Record<string, string>)[normalizedCode] ?? "");
  const localUrl = $derived(localFile ? `${base}/logos/nations/${localFile}` : "");

  let failed = $state(false);

  $effect(() => {
    void normalizedCode;
    failed = false;
  });

  const activeUrl = $derived(!failed && localUrl ? localUrl : "");
  const badgeCode = $derived((normalizedCode || name.slice(0, 3) || "???").slice(0, 3));
</script>

{#if activeUrl}
  {#if framed}
    <span
      class="inline-flex shrink-0 items-center justify-center rounded-[2px] border border-white/15 bg-[#161616] p-1"
      style="width:{size + 10}px;height:{size + 10}px"
      title={name || normalizedCode}>
      <img
        src={activeUrl}
        alt={name ? `Verbandslogo ${name}` : ""}
        width={size}
        height={size}
        loading="lazy"
        onerror={() => (failed = true)}
        class="object-contain drop-shadow-[0_0_2px_rgba(255,255,255,0.3)]"
        style="width:{size}px;height:{size}px" />
    </span>
  {:else}
    <img
      src={activeUrl}
      alt={name ? `Verbandslogo ${name}` : ""}
      width={size}
      height={size}
      loading="lazy"
      onerror={() => (failed = true)}
      class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_0_1.5px_rgba(255,255,255,0.45)]"
      style="width:{size}px;height:{size}px" />
  {/if}
{:else}
  <span
    aria-hidden="true"
    title={name || normalizedCode}
    class="inline-flex shrink-0 items-center justify-center rounded-[2px] border border-nv-primary/45 bg-nv-primary/15 font-mono font-bold tracking-wider text-nv-primary select-none align-middle"
    style="width:{framed ? size + 10 : size}px;height:{framed ? size + 10 : size}px;font-size:{Math.max(8, Math.round((framed ? size + 6 : size) * 0.34))}px;line-height:1">
    {badgeCode}
  </span>
{/if}
