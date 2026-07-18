<script>
  import ChangedDot from './ChangedDot.svelte';
  // One macOS form row: label + optional subtitle left, slider and a
  // stepper-equipped value field right (macOS 27 kit metrics: 42px row,
  // 16px gap, SF Pro Medium 13/16 + 11/14, 24px field with a 20px stepper).
  // Interaction contract unchanged from the verified pass-1 logic.
  let {
    label,
    hint = '',
    value = 0,
    min = 0,
    max = 100,
    step = 1,
    unit = '',
    changed = false,
    baseline = undefined,
    onpreview = () => {},
    oncommit = () => {},
  } = $props();

  let draft = $state(0);
  let editing = $state(false);
  let text = $state(null);
  let idleCommit = 0;

  const precision = $derived(Math.max(0, String(step).split('.')[1]?.length ?? 0));
  // a coupled range can collapse (e.g. Indicator offset's max tracks
  // Bottom padding): guard the fill against a zero span and disable the
  // controls instead of painting a NaN track with an immovable thumb
  const disabled = $derived(!(max - min > 0));
  const fill = $derived(disabled ? 0 : Math.max(0, Math.min(100, ((draft - min) / (max - min)) * 100)));
  const displayValue = $derived(text ?? draft.toFixed(precision));

  $effect(() => {
    const canonical = Number(value);
    // clamp into the current range: min/max can move while the canonical
    // value stands still, leaving the thumb clamped but the field stale
    if (!editing && Number.isFinite(canonical)) {
      draft = Math.max(min, Math.min(disabled ? min : max, canonical));
    }
  });

  $effect(() => () => clearTimeout(idleCommit));

  function bounded(raw) {
    const numeric = Number(raw);
    if (!Number.isFinite(numeric)) return null;
    return Math.max(min, Math.min(max, numeric));
  }

  // Slider and stepper path: live preview plus idle auto-commit.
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

  function stepBy(direction) {
    text = null;
    schedule(draft + direction * step);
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
    <span class="label-line">
      <label for={`row-${label.replaceAll(' ', '-').toLowerCase()}`}>{label}</label>
      <ChangedDot {changed} from={baseline} to={value} format={(v) => `${v}${unit}`} onrestore={baseline === undefined ? null : (v) => oncommit(v)} />
    </span>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <input
    class="row-range"
    type="range"
    {min}
    {max}
    {step}
    {disabled}
    value={draft}
    style={`--fill: ${fill}%`}
    onpointerdown={() => (editing = true)}
    oninput={(event) => schedule(event.currentTarget.valueAsNumber)}
    onchange={commitSlider}
    aria-label={label}
  />
  <div class="row-value">
    <div class="stepper-field">
      <input
        id={`row-${label.replaceAll(' ', '-').toLowerCase()}`}
        type="number"
        {min}
        {max}
        {step}
        {disabled}
        value={displayValue}
        onfocus={() => (editing = true)}
        oninput={numberInput}
        onblur={settleNumber}
        onkeydown={numberKeydown}
        aria-label={`${label} value`}
      />
      <div class="stepper">
        <button tabindex="-1" {disabled} onclick={() => stepBy(1)} aria-label={`Increase ${label}`}>
          <svg viewBox="0 0 10 10"><path d="m2.2 6.2 2.8-2.8 2.8 2.8"></path></svg>
        </button>
        <i></i>
        <button tabindex="-1" {disabled} onclick={() => stepBy(-1)} aria-label={`Decrease ${label}`}>
          <svg viewBox="0 0 10 10"><path d="m2.2 3.8 2.8 2.8 2.8-2.8"></path></svg>
        </button>
      </div>
    </div>
    <span class="row-unit">{unit}</span>
  </div>
</div>

<style>
  .slider-row {
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 158px auto;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
  }
  :global(.group > *) + .slider-row { border-top: 1px solid var(--hairline); }

  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .label-line { min-width: 0; display: flex; align-items: center; gap: 7px; }
  label {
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
      linear-gradient(rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0.1));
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
  .row-range:disabled { opacity: 0.4; }
  .stepper-field:has(input:disabled) { opacity: 0.55; }
  .row-range:focus-visible::-webkit-slider-thumb {
    box-shadow:
      0 0 0 3.5px var(--accent-soft),
      0 0.5px 1px rgba(0, 0, 0, 0.35),
      0 2px 5px rgba(0, 0, 0, 0.25);
  }

  .row-value {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 5px;
  }
  /* kit "Stepper/Inside Field": 24px field, 20px chevron column */
  .stepper-field {
    display: flex;
    align-items: stretch;
    height: 24px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
    overflow: hidden;
    transition: border-color 120ms ease, box-shadow 120ms ease;
  }
  .stepper-field:focus-within {
    border-color: var(--accent-line);
    box-shadow:
      0 0 0 3px var(--accent-soft),
      inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .stepper-field input {
    width: 46px;
    padding: 0 5px;
    border: 0;
    outline: 0;
    color: var(--ink-hi);
    background: transparent;
    text-align: right;
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 510;
    font-variant-numeric: tabular-nums;
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .stepper-field input::-webkit-inner-spin-button,
  .stepper-field input::-webkit-outer-spin-button { display: none; }
  .stepper {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 19px;
    border-left: 1px solid rgba(255, 255, 255, 0.05);
  }
  .stepper button {
    flex: 1;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    color: rgba(255, 255, 255, 0.4);
    background: rgba(255, 255, 255, 0.055);
    cursor: default;
    /* same fade as the pop-up button (tailwind duration-200 ease-out) */
    transition: all 200ms cubic-bezier(0, 0, 0.2, 1);
  }
  .stepper button:hover { background: rgba(255, 255, 255, 0.11); color: var(--ink-hi); }
  .stepper button:active { background: rgba(255, 255, 255, 0.16); }
  .stepper svg { width: 9px; height: 9px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .stepper i {
    position: absolute;
    left: 3px;
    right: 3px;
    top: 50%;
    height: 1px;
    background: rgba(255, 255, 255, 0.07);
    pointer-events: none;
  }
  /* constant-width unit slot keeps every field's right edge aligned */
  .row-unit {
    width: 16px;
    color: var(--ink-lo);
    font-size: 11px;
  }
</style>
