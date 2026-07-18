<script>
  import ChangedDot from './ChangedDot.svelte';
  // macOS form row with the kit's regular Toggle: 54x24 pill track,
  // 32x20 white capsule knob inset 2px, 20px travel; off track =
  // labels/primary at 6% (dark: white at 10%).
  let { label, hint = '', checked = false, changed = false, disabled = false, baseline = undefined, onchange = () => {} } = $props();
</script>

<button
  class="toggle-row"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="row-copy">
    <span class="label-line">
      <strong>{label}</strong>
      <ChangedDot {changed} from={baseline} to={checked} format={(v) => (v ? 'On' : 'Off')} onrestore={baseline === undefined ? null : (v) => onchange(v)} />
    </span>
    {#if hint}<small>{hint}</small>{/if}
  </span>
  <span class="switch" aria-hidden="true"><i></i></span>
</button>

<style>
  .toggle-row {
    width: 100%;
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
    border: 0;
    color: inherit;
    background: transparent;
    text-align: left;
    cursor: default;
  }
  :global(.group > *) + .toggle-row { border-top: 1px solid var(--hairline); }

  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .label-line { min-width: 0; display: flex; align-items: center; gap: 7px; }
  strong {
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    overflow: hidden;
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .switch {
    position: relative;
    width: 54px;
    height: 24px;
    border-radius: 100px;
    background: rgba(255, 255, 255, 0.1);
    transition: background 160ms ease;
    will-change: transform;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
  }
  .switch i {
    position: absolute;
    left: 3px;
    top: 3px;
    width: 30px;
    height: 18px;
    border-radius: 100px;
    background: #fff;
    /* soft wide halo: a tight offset shadow reads as the knob sitting
       low against the bright accent track */
    box-shadow: 0 1px 10px 2px rgba(0, 0, 0, 0.15);
    transition: transform 180ms cubic-bezier(0.25, 0.8, 0.3, 1);
    will-change: transform;
  }
  .toggle-row.on .switch { background: var(--accent); }
  .toggle-row.on .switch i { transform: translateX(18px); }
  /* pressed capsule stretches toward the direction it will travel:
     off grows right (origin left), on grows left (origin right, same
     18px travel so it never drifts) */
  .toggle-row:active .switch i {
    transform: scaleX(1.1);
    will-change: transform;
    transform-origin: left center;
  }
  .toggle-row.on:active .switch i {
    transform: translateX(18px) scaleX(1.1);
    will-change: transform;
    transform-origin: right center;
    box-shadow: 0 1px 10px 2px rgba(0, 0, 0, 0.3);
  }
  .toggle-row:disabled { opacity: 0.45; }
  .toggle-row:focus { outline: 0; }
  .toggle-row:focus-visible .switch { box-shadow: 0 0 0 3.5px var(--accent-soft); }
</style>
