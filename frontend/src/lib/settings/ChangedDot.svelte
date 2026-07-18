<script>
  // The blue "changed from baseline" indicator. Kept in one place so its
  // fade in-and-out is identical everywhere it appears. When the host row
  // supplies its baseline, the dot becomes the per-setting restore: hover
  // shows "old → new", click commits the baseline value back. Rendered as a
  // role=button <i> (not <button>) because some rows nest it inside their
  // own button element (ToggleRow).
  import { fade } from 'svelte/transition';
  import { tip } from './tooltip.js';

  let {
    changed = false,
    from = undefined,
    to = undefined,
    format = (v) => String(v),
    onrestore = null,
    label = 'Changed from baseline',
  } = $props();

  const restorable = $derived(typeof onrestore === 'function' && from !== undefined);
  const detail = $derived(
    from !== undefined && to !== undefined
      ? `${format(from)} → ${format(to)}${restorable ? ' — click restores' : ''}`
      : label,
  );

  function restore(event) {
    // Rows like ToggleRow wrap the dot in their own control; a restore
    // click must not also flip that control.
    event.stopPropagation();
    event.preventDefault();
    if (restorable) onrestore(from);
  }
</script>

{#if changed}
  {#if restorable}
    <i
      class="changed-dot restorable"
      role="button"
      tabindex="-1"
      use:tip={detail}
      aria-label={`Restore ${format(from)}`}
      onclick={restore}
      onpointerdown={(e) => e.stopPropagation()}
      in:fade={{ duration: 150 }}
      out:fade={{ duration: 200 }}
    ></i>
  {:else}
    <i
      class="changed-dot"
      use:tip={detail}
      aria-label={label}
      in:fade={{ duration: 150 }}
      out:fade={{ duration: 200 }}
    ></i>
  {/if}
{/if}

<style>
  /* Base .changed-dot look lives in settings.css; only the restore
     affordance is component-local. The padding box widens the hit target
     without moving the visual dot. */
  .changed-dot.restorable {
    box-sizing: content-box;
    padding: 5px;
    margin: -5px;
    background-clip: content-box;
    cursor: default;
  }
  .changed-dot.restorable:hover {
    transform: scale(1.35);
  }
</style>
