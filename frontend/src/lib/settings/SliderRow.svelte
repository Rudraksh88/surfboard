<script>
  // One macOS System Settings row: label + hint left, slider and value field
  // right. Interaction contract unchanged from the verified pass-1 logic:
  // typed text settles on blur/Enter, slider previews per frame with an idle
  // commit, Escape cancels the edit without bubbling to the window.
  let {
    label,
    hint = '',
    value = 0,
    min = 0,
    max = 100,
    step = 1,
    unit = '',
    onpreview = () => {},
    oncommit = () => {},
  } = $props();

  let draft = $state(0);
  let editing = $state(false);
  let text = $state(null);
  let idleCommit = 0;

  const precision = $derived(Math.max(0, String(step).split('.')[1]?.length ?? 0));
  const fill = $derived(Math.max(0, Math.min(100, ((draft - min) / (max - min)) * 100)));
  const displayValue = $derived(text ?? draft.toFixed(precision));

  $effect(() => {
    const canonical = Number(value);
    if (!editing && Number.isFinite(canonical)) draft = canonical;
  });

  $effect(() => () => clearTimeout(idleCommit));

  function bounded(raw) {
    const numeric = Number(raw);
    if (!Number.isFinite(numeric)) return null;
    return Math.max(min, Math.min(max, numeric));
  }

  function schedule(value) {
    const next = bounded(value);
    if (next === null) return;
    editing = true;
    draft = next;
    onpreview(next);
    clearTimeout(idleCommit);
    idleCommit = setTimeout(commitSlider, 220);
  }

  function commitSlider() {
    clearTimeout(idleCommit);
    if (!editing) return;
    editing = false;
    oncommit(draft);
  }

  function numberInput(event) {
    editing = true;
    const raw = event.currentTarget.value;
    if (raw === '') return;
    text = raw;
    const numeric = Number(raw);
    if (Number.isFinite(numeric) && numeric >= min && numeric <= max) {
      draft = numeric;
      onpreview(numeric);
    }
  }

  function settleNumber() {
    if (!editing && text === null) return;
    const next = bounded(text ?? draft);
    text = null;
    editing = false;
    if (next === null) {
      draft = Number(value);
      return;
    }
    draft = next;
    onpreview(next);
    oncommit(next);
  }

  function cancelNumber() {
    text = null;
    editing = false;
    draft = Number(value);
    onpreview(draft);
  }

  function numberKeydown(event) {
    if (event.key === 'Enter') {
      event.stopPropagation();
      settleNumber();
      event.currentTarget.blur();
    } else if (event.key === 'Escape') {
      event.stopPropagation();
      cancelNumber();
      event.currentTarget.blur();
    }
  }
</script>

<div class="slider-row">
  <div class="row-copy">
    <label for={`row-${label.replaceAll(' ', '-').toLowerCase()}`}>{label}</label>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <input
    class="row-range"
    type="range"
    {min}
    {max}
    {step}
    value={draft}
    style={`--fill: ${fill}%`}
    onpointerdown={() => (editing = true)}
    oninput={(event) => schedule(event.currentTarget.valueAsNumber)}
    onchange={commitSlider}
    aria-label={label}
  />
  <div class="row-value">
    <input
      id={`row-${label.replaceAll(' ', '-').toLowerCase()}`}
      type="number"
      {min}
      {max}
      {step}
      value={displayValue}
      onfocus={() => (editing = true)}
      oninput={numberInput}
      onblur={settleNumber}
      onkeydown={numberKeydown}
      aria-label={`${label} value`}
    />
    <span class="row-unit">{unit}</span>
  </div>
</div>

<style>
  .slider-row {
    min-height: 46px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 168px auto;
    align-items: center;
    gap: 14px;
    padding: 7px 14px;
  }
  .slider-row + .slider-row { border-top: 1px solid rgba(255, 255, 255, 0.055); }

  .row-copy { min-width: 0; display: grid; gap: 1px; }
  label {
    color: var(--ink-hi);
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0.005em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    overflow: hidden;
    color: var(--ink-lo);
    font-size: 11px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  /* macOS slider: hairline track, accent fill, plain white knob */
  .row-range {
    width: 100%;
    height: 20px;
    margin: 0;
    appearance: none;
    -webkit-appearance: none;
    border: 0;
    outline: 0;
    background: transparent;
    cursor: default;
  }
  .row-range::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background:
      linear-gradient(90deg, var(--accent) var(--fill), transparent var(--fill)),
      linear-gradient(rgba(255, 255, 255, 0.16), rgba(255, 255, 255, 0.16));
  }
  .row-range::-webkit-slider-thumb {
    width: 19px;
    height: 19px;
    margin-top: -7.5px;
    appearance: none;
    -webkit-appearance: none;
    border: 0.5px solid rgba(0, 0, 0, 0.12);
    border-radius: 50%;
    background: #e8e8ea;
    box-shadow:
      0 0.5px 1px rgba(0, 0, 0, 0.35),
      0 2px 5px rgba(0, 0, 0, 0.25);
  }
  .row-range:active::-webkit-slider-thumb { background: #d6d6da; }
  .row-range:focus-visible::-webkit-slider-thumb {
    box-shadow:
      0 0 0 3.5px var(--accent-soft),
      0 0.5px 1px rgba(0, 0, 0, 0.35),
      0 2px 5px rgba(0, 0, 0, 0.25);
  }

  /* macOS text field, right aligned value */
  .row-value {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 5px;
  }
  .row-value input {
    width: 64px;
    height: 24px;
    padding: 0 5px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 6px;
    outline: 0;
    color: var(--ink-hi);
    background: rgba(0, 0, 0, 0.22);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
    text-align: right;
    font-family: var(--font-ui);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    transition: border-color 120ms ease, box-shadow 120ms ease;
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .row-value input::-webkit-inner-spin-button,
  .row-value input::-webkit-outer-spin-button { display: none; }
  .row-value input:focus {
    border-color: var(--accent-line);
    box-shadow:
      0 0 0 3px var(--accent-soft),
      inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  /* constant-width unit slot so every field's right edge lines up,
     with or without a unit */
  .row-unit {
    width: 16px;
    color: var(--ink-lo);
    font-size: 11px;
  }
</style>
