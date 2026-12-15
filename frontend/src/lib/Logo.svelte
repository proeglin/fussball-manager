<script lang="ts">
  import logos from "./logos.json";

  let { name, size = 24 }: { name: string; size?: number } = $props();
  const url = $derived((logos.clubs as Record<string, string>)[name] ?? "");
</script>

{#if url}
  <img
    src={url}
    alt=""
    width={size}
    height={size}
    loading="lazy"
    class="inline-block shrink-0 object-contain align-middle drop-shadow-[0_0_1px_rgba(255,255,255,0.45)]"
    style="width:{size}px;height:{size}px" />
{/if}
