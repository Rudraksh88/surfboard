<script>
  // macOS form row with the kit's regular Toggle: 54x24 pill track,
  // 32x20 white capsule knob inset 2px, 20px travel; off track =
  // labels/primary at 6% (dark: white at 10%).
  let { label, hint = '', checked = false, onchange = () => {} } = $props();
</script>

<button
  class="toggle-row"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  onclick={() => onchange(!checked)}
>
  <span class="row-copy">
    <strong>{label}</strong>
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
    padding: 6px 14px;
    border: 0;
    color: inherit;
    background: transparent;
    text-align: left;
    cursor: default;
  }
  :global(.group > *) + .toggle-row { border-top: 1px solid var(--hairline); }

  .row-copy { min-width: 0; display: grid; gap: 2px; }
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
  }
  .switch i {
    position: absolute;
    left: 2px;
    top: 50%;
    width: 32px;
    height: 20px;
    border-radius: 100px;
    background: #fff;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.08), 0 0.5px 1px rgba(0, 0, 0, 0.1);
    /* translateY keeps the capsule optically centered at fractional scales */
    transform: translateY(-50%);
    transition: transform 180ms cubic-bezier(0.25, 0.8, 0.3, 1);
  }
  .toggle-row.on .switch { background: var(--accent); }
  .toggle-row.on .switch i { transform: translateY(-50%) translateX(18px); }
  /* pressed capsule stretches toward the direction it will travel:
     off grows right (origin left), on grows left (origin right, same
     18px travel so it never drifts) */
  .toggle-row:active .switch i {
    transform: translateY(-50%) scaleX(1.1);
    transform-origin: left center;
  }
  .toggle-row.on:active .switch i {
    transform: translateY(-50%) translateX(18px) scaleX(1.1);
    transform-origin: right center;
  }
  .toggle-row:focus { outline: 0; }
  .toggle-row:focus-visible .switch { box-shadow: 0 0 0 3.5px var(--accent-soft); }
</style>
