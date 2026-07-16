<script>
  // The blue "changed from baseline" indicator. Kept in one place so its
  // fade in-and-out is identical everywhere it appears.
  import { fade } from 'svelte/transition';
  let { changed = false, label = 'Changed from baseline' } = $props();
</script>

{#if changed}
  <i
    class="changed-dot"
    title={label}
    aria-label={label}
    in:fade={{ duration: 150 }}
    out:fade={{ duration: 200 }}
  ></i>
{/if}
