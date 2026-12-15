<script lang="ts">
  import logos from "./logos.json";

  let { id, size = 32 }: { id: string; size?: number } = $props();
  const url = $derived((logos.competitions as Record<string, string>)[id] ?? "");
</script>

{#if url}
  <img
    src={url}
    alt=""
    width={size}
    height={size}
    loading="lazy"
    class="inline-block shrink-0 object-contain align-middle"
    style="width:{size}px;height:{size}px" />
{/if}
