<script>
  let {
    label,
    hint = '',
    value = 0,
    min = 0,
    max = 100,
    step = 1,
    unit = '',
    accent = 'blue',
    onpreview = () => {},
    oncommit = () => {},
  } = $props();

  let draft = $state(0);
  let editing = $state(false);
  // Raw keyboard text while the number field is focused. Typing must never be
  // clamped or committed mid-edit (an early "2" for "250" would commit the
  // minimum); the value settles on Enter/blur.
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

  // Slider path: live preview plus idle auto-commit.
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

  // Number path: previews only values already inside range, commits on settle.
  function numberInput(event) {
    editing = true;
    const raw = event.currentTarget.value;
    // Chrome reports "" for interim bad input like "2."; keep the previous
    // text so the rerender doesn't wipe what the user is typing.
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
    // The settings window closes on Escape at the window level; an in-field
    // Escape only cancels this edit.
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

<div class="surface-control" class:editing data-accent={accent}>
  <div class="control-copy">
    <label for={`surface-${label.replaceAll(' ', '-').toLowerCase()}`}>{label}</label>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <div class="control-value">
    <input
      class="number-input"
      id={`surface-${label.replaceAll(' ', '-').toLowerCase()}`}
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
  <input
    class="range-input"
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
  .surface-control {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: 'copy value' 'range range';
    gap: 10px 9px;
    padding: 13px 12px;
    border: 1px solid rgba(255,255,255,.068);
    border-radius: 11px;
    background: linear-gradient(145deg, rgba(255,255,255,.043), rgba(255,255,255,.016));
    box-shadow: inset 0 1px rgba(255,255,255,.025);
    transition: border-color 140ms ease, background 140ms ease;
  }
  .surface-control.editing { border-color: rgba(105,154,255,.2); background: rgba(74,104,170,.055); }
  .surface-control[data-accent='pink'].editing { border-color: rgba(255,101,151,.19); background: rgba(166,62,104,.045); }
  .control-copy { grid-area: copy; min-width: 0; display: grid; gap: 3px; }
  label { color: rgba(255,255,255,.72); font-size: 9.5px; font-weight: 620; }
  small { overflow: hidden; color: rgba(255,255,255,.3); font-size: 7.4px; white-space: nowrap; text-overflow: ellipsis; }
  .control-value { grid-area: value; display: flex; align-items: center; gap: 3px; }
  .control-value span { color: rgba(255,255,255,.3); font-size: 7.5px; }
  .number-input {
    width: 62px;
    height: 25px;
    padding: 0 6px;
    border: 1px solid rgba(255,255,255,.075);
    border-radius: 7px;
    outline: 0;
    color: rgba(255,255,255,.76);
    background: rgba(0,0,0,.16);
    text-align: right;
    font: 580 9px/1 ui-monospace, SFMono-Regular, monospace;
    font-variant-numeric: tabular-nums;
  }
  .number-input:focus { border-color: rgba(117,159,255,.36); box-shadow: 0 0 0 2px rgba(77,119,220,.08); }
  [data-accent='pink'] .number-input:focus { border-color: rgba(255,105,151,.34); box-shadow: 0 0 0 2px rgba(210,65,117,.07); }
  .number-input::-webkit-inner-spin-button { opacity: .28; }
  .range-input {
    grid-area: range;
    width: 100%;
    height: 13px;
    margin: 0;
    appearance: none;
    -webkit-appearance: none;
    border: 0;
    outline: 0;
    background: transparent;
    cursor: pointer;
  }
  .range-input::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 3px;
    background: linear-gradient(90deg, #4d9eff var(--fill), rgba(255,255,255,.09) var(--fill));
  }
  [data-accent='pink'] .range-input::-webkit-slider-runnable-track {
    background: linear-gradient(90deg, #ed568f var(--fill), rgba(255,255,255,.09) var(--fill));
  }
  .range-input::-webkit-slider-thumb {
    width: 13px;
    height: 13px;
    margin-top: -5px;
    appearance: none;
    -webkit-appearance: none;
    border: 2px solid #84b8ff;
    border-radius: 50%;
    background: #e6f0ff;
    box-shadow: 0 2px 7px rgba(0,0,0,.42), 0 0 0 3px rgba(78,143,255,.11);
  }
  [data-accent='pink'] .range-input::-webkit-slider-thumb { border-color: #ff83ad; background: #fff0f5; box-shadow: 0 2px 7px rgba(0,0,0,.42), 0 0 0 3px rgba(238,72,132,.1); }
  .range-input:focus-visible::-webkit-slider-thumb { box-shadow: 0 0 0 4px rgba(100,158,255,.24); }
</style>
