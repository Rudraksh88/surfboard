<script>
  // macOS pop-up button (kit: 24px height, radius 6, 12px left inset,
  // stacked chevrons in a trailing block). A transparent native <select>
  // covers the control so the menu is the platform one.
  let { value, options = [], label = '', compact = false, onchange = () => {} } = $props();

  const current = $derived(options.find((option) => option.value === value)?.label ?? '');
</script>

<div class="popup-button" class:compact>
  <span class="popup-label">{current}</span>
  <span class="popup-chevrons" aria-hidden="true">
    <svg viewBox="0 0 10 12"><path d="m2.5 4.4 2.5-2.5 2.5 2.5m-5 3.2 2.5 2.5 2.5-2.5"></path></svg>
  </span>
  <select {value} onchange={(event) => onchange(event.currentTarget.value)} aria-label={label}>
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
</div>

<style>
  .popup-button {
    position: relative;
    height: 24px;
    min-width: 110px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 12px;
    padding-right: 2px;
    border-radius: var(--control-radius);
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
  }
  .popup-button.compact { min-width: 76px; height: 22px; }
  .popup-button:hover { background: rgba(255, 255, 255, 0.13); }
  .popup-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink-hi);
    font-size: 13px;
    font-weight: 510;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .compact .popup-label { font-size: 12px; }
  .popup-chevrons {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    flex: 0 0 20px;
  }
  .popup-chevrons svg {
    width: 11px;
    height: 13px;
    fill: none;
    stroke: var(--ink-hi);
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .popup-button select {
    position: absolute;
    inset: 0;
    width: 100%;
    opacity: 0;
    cursor: default;
  }
  .popup-button:focus-within {
    box-shadow:
      0 0 0 3px var(--accent-soft),
      inset 0 0.5px 0 rgba(255, 255, 255, 0.08),
      0 0.5px 1.5px rgba(0, 0, 0, 0.18);
  }
</style>
