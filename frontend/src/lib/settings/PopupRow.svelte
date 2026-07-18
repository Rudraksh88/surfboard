<script>
  // macOS form row hosting a pop-up button on the trailing edge.
  import PopupButton from './PopupButton.svelte';
  import ChangedDot from './ChangedDot.svelte';

  let { label, hint = '', value, options = [], changed = false, baseline = undefined, onchange = () => {} } = $props();

  const optionLabel = (v) => options.find((option) => option.value === v)?.label ?? String(v);
</script>

<div class="popup-row">
  <div class="row-copy">
    <span class="label-line">
      <span class="row-label">{label}</span>
      <ChangedDot {changed} from={baseline} to={value} format={optionLabel} onrestore={baseline === undefined ? null : (v) => onchange(v)} />
    </span>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <PopupButton {value} {options} {label} {onchange} />
</div>

<style>
  .popup-row {
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
  }
  :global(.group > *) + .popup-row { border-top: 1px solid var(--hairline); }

  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .label-line { min-width: 0; display: flex; align-items: center; gap: 7px; }
  .row-label {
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
</style>
