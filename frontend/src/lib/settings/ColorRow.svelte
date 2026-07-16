<script>
  let {
    label,
    hint = '',
    value = '#000000',
    changed = false,
    onpreview = () => {},
    oncommit = () => {},
  } = $props();

  let draft = $state('#000000');
  let editing = $state(false);

  $effect(() => {
    if (!editing && /^#[0-9a-f]{6}$/i.test(value)) draft = value;
  });

  function preview(event) {
    editing = true;
    draft = event.currentTarget.value.toUpperCase();
    onpreview(draft);
  }

  function commit() {
    if (!editing) return;
    editing = false;
    oncommit(draft);
  }
</script>

<div class="color-row">
  <div class="row-copy">
    <span class="label-line">
      <span class="row-label">{label}</span>
      {#if changed}<i class="changed-dot" title="Changed from baseline" aria-label="Changed from baseline"></i>{/if}
    </span>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <label class="color-field" aria-label={label}>
    <input type="color" value={draft} oninput={preview} onchange={commit} onblur={commit} />
    <span class="swatch" style={`--swatch: ${draft}`}></span>
    <span class="hex">{draft}</span>
  </label>
</div>

<style>
  .color-row {
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 6px 14px;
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
  .color-field {
    position: relative;
    height: 26px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 9px 0 5px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .color-field:focus-within {
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .color-field input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: default;
  }
  .swatch {
    width: 18px;
    height: 18px;
    border-radius: 4px;
    background: var(--swatch);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18), 0 0 0 0.5px rgba(0, 0, 0, 0.5);
  }
  .hex {
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 500;
  }
</style>
