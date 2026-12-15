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
    class="inline-block shrink-0 object-contain align-middle"
    style="width:{size}px;height:{size}px" />
{/if}
