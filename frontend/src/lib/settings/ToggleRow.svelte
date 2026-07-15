<script>
  // macOS form row with an NSSwitch-style toggle (AppKit regular metrics:
  // 38x22 track, 18px knob; on = accent fill like a custom accent color).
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
    width: 38px;
    height: 22px;
    border-radius: 11px;
    background: rgba(255, 255, 255, 0.16);
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.14);
    transition: background 160ms ease;
  }
  .switch i {
    position: absolute;
    left: 2px;
    top: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow:
      0 0.5px 1px rgba(0, 0, 0, 0.3),
      0 2px 5px rgba(0, 0, 0, 0.25);
    transition: transform 180ms cubic-bezier(0.25, 0.8, 0.3, 1);
  }
  .toggle-row.on .switch { background: var(--accent); }
  .toggle-row.on .switch i { transform: translateX(16px); }
  .toggle-row:active .switch i { transform: scaleX(1.1); transform-origin: left center; }
  .toggle-row.on:active .switch i { transform: translateX(14px) scaleX(1.1); }
  .toggle-row:focus-visible { outline: 0; }
  .toggle-row:focus-visible .switch { box-shadow: 0 0 0 3.5px var(--accent-soft), inset 0 1px 2px rgba(0, 0, 0, 0.14); }
</style>
