<script>
  // The blue "changed from baseline" indicator. Kept in one place so its
  // fade in-and-out is identical everywhere it appears. When the host row
  // supplies its baseline, the dot doubles as the per-setting restore:
  // hover shows "old → new", click commits the baseline value back. One
  // plain <i> in both cases — the visual is exactly the classic dot, and
  // some rows nest it inside their own button element (ToggleRow), so a
  // real <button> is off the table anyway.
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
    // A restore click must not also activate the row control wrapping us.
    event.stopPropagation();
    event.preventDefault();
    if (restorable) onrestore(from);
  }
</script>

{#if changed}
  <i
    class="changed-dot"
    class:restorable
    role={restorable ? 'button' : undefined}
    use:tip={{ text: detail, above: true }}
    aria-label={restorable ? `Restore ${format(from)}` : label}
    onclick={restorable ? restore : undefined}
    onpointerdown={restorable ? (e) => e.stopPropagation() : undefined}
    in:fade={{ duration: 150 }}
    out:fade={{ duration: 200 }}
  ></i>
{/if}

<style>
  /* The visible dot is 6px; a pseudo-element widens the click/hover target
     without touching the dot's box (its glow box-shadow hugs the border-box,
     so padding tricks would re-draw the halo around a bigger box). */
  .changed-dot.restorable {
    position: relative;
  }
  .changed-dot.restorable::after {
    content: '';
    position: absolute;
    inset: -7px;
  }
</style>
