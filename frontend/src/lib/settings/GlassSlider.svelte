<script>
  // Same interaction contract as SurfaceControl (settle-on-blur/Enter typing,
  // rAF-previewed slider with idle commit) with the v2 instrument skin.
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

<div class="glass-slider" class:editing>
  <div class="gs-head">
    <div class="gs-copy">
      <label for={`gs-${label.replaceAll(' ', '-').toLowerCase()}`}>{label}</label>
      {#if hint}<small>{hint}</small>{/if}
    </div>
    <div class="gs-value">
      <input
        id={`gs-${label.replaceAll(' ', '-').toLowerCase()}`}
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
      {#if unit}<span>{unit}</span>{/if}
    </div>
  </div>
  <input
    class="gs-range"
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
</div>

<style>
  .glass-slider {
    display: grid;
    gap: 7px;
    padding: 11px 2px 13px;
  }
  .glass-slider + .glass-slider { border-top: 1px solid rgba(255, 255, 255, 0.05); }
  .gs-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .gs-copy { min-width: 0; display: flex; align-items: baseline; gap: 8px; }
  label {
    color: var(--ink-hi);
    font-size: 12.5px;
    font-weight: 500;
    letter-spacing: 0.01em;
    white-space: nowrap;
  }
  small {
    overflow: hidden;
    color: var(--ink-lo);
    font-size: 10.5px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .gs-value {
    display: flex;
    align-items: baseline;
    gap: 4px;
    flex: 0 0 auto;
  }
  .gs-value input {
    width: 58px;
    padding: 2px 4px;
    border: 1px solid transparent;
    border-radius: 6px;
    outline: 0;
    color: var(--ink-hi);
    background: transparent;
    text-align: right;
    font: 500 12px/1.2 var(--font-mono);
    font-variant-numeric: tabular-nums;
    transition: border-color 120ms ease, background 120ms ease, color 120ms ease;
    appearance: textfield;
    -moz-appearance: textfield;
  }
  /* readout lights up while the control is being adjusted */
  .glass-slider.editing .gs-value input { color: var(--accent); }
  .gs-value input::-webkit-inner-spin-button,
  .gs-value input::-webkit-outer-spin-button { display: none; }
  .gs-value input:hover { background: rgba(255, 255, 255, 0.05); }
  .gs-value input:focus {
    border-color: var(--accent-line);
    background: rgba(0, 0, 0, 0.28);
    color: var(--ink-hi);
  }
  .gs-value span {
    color: var(--ink-lo);
    font: 500 10px/1 var(--font-mono);
  }
  .gs-range {
    width: 100%;
    height: 20px;
    margin: 0;
    appearance: none;
    -webkit-appearance: none;
    border: 0;
    outline: 0;
    background: transparent;
    cursor: pointer;
  }
  .gs-range::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 4px;
    background:
      linear-gradient(90deg, var(--accent) var(--fill), transparent var(--fill)),
      linear-gradient(rgba(0, 0, 0, 0.34), rgba(0, 0, 0, 0.34));
    box-shadow:
      inset 0 1px 2px rgba(0, 0, 0, 0.5),
      inset 0 -0.5px 0 rgba(255, 255, 255, 0.07);
  }
  .gs-range::-webkit-slider-thumb {
    width: 17px;
    height: 17px;
    margin-top: -6.5px;
    appearance: none;
    -webkit-appearance: none;
    border: 0;
    border-radius: 50%;
    background:
      radial-gradient(circle at 32% 26%, rgba(255, 255, 255, 0.95), rgba(255, 255, 255, 0.55) 38%, rgba(215, 222, 235, 0.32) 62%, rgba(190, 198, 214, 0.22));
    box-shadow:
      inset 0 0.5px 0.5px rgba(255, 255, 255, 0.9),
      inset 0 -1px 2px rgba(20, 24, 34, 0.28),
      0 1px 4px rgba(0, 0, 0, 0.45),
      0 4px 10px rgba(0, 0, 0, 0.28);
    transition: transform 120ms ease;
  }
  .gs-range:active::-webkit-slider-thumb { transform: scale(1.12); }
  .gs-range:focus-visible::-webkit-slider-thumb {
    box-shadow:
      inset 0 0.5px 0.5px rgba(255, 255, 255, 0.9),
      inset 0 -1px 2px rgba(20, 24, 34, 0.28),
      0 0 0 3px var(--accent-soft),
      0 1px 4px rgba(0, 0, 0, 0.45);
  }
</style>
