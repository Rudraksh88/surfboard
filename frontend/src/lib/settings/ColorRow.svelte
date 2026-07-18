<script>
  import ChangedDot from './ChangedDot.svelte';
  import ColorPicker from './ColorPicker.svelte';
  let {
    label,
    hint = '',
    value = '#000000',
    changed = false,
    baseline = undefined,
    onpreview = () => {},
    oncommit = () => {},
  } = $props();
</script>

<div class="color-row">
  <div class="row-copy">
    <span class="label-line">
      <span class="row-label">{label}</span>
      <ChangedDot {changed} from={baseline} to={value} onrestore={baseline === undefined ? null : (v) => oncommit(v)} />
    </span>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <ColorPicker {label} {value} {onpreview} {oncommit} />
</div>

<style>
  .color-row {
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
  }
  :global(.group > *) + .color-row { border-top: 1px solid var(--hairline); }
  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .label-line { min-width: 0; display: flex; align-items: center; gap: 7px; }
  .row-label {
    overflow: hidden;
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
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
