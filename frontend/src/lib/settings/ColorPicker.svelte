<script>
  import { onDestroy, tick } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { hexToHsv, hsvToHex, normalizeHexColor, parseHexColor } from '../color.js';

  let {
    label,
    value = '#000000',
    onpreview = () => {},
    oncommit = () => {},
  } = $props();

  const PICKER_WIDTH = 278;
  const PICKER_HEIGHT = 306;
  const PICKER_GAP = 7;
  const PRESETS = [
    '#FFFFFF', '#D1D1D6', '#8E8E93', '#3A3A3C', '#000000', '#FF453A',
    '#FF9F0A', '#FFD60A', '#30D158', '#64D2FF', '#0A84FF', '#5E5CE6',
    '#BF5AF2', '#FF375F',
  ];

  let open = $state(false);
  let button = $state(null);
  let picker = $state(null);
  let colorField = $state(null);
  let pickerStyle = $state('');
  let opensAbove = $state(false);
  let draft = $state('#000000');
  let lastCommitted = $state('#000000');
  let hexText = $state('#000000');
  let hsv = $state({ h: 0, s: 0, v: 0 });
  let draggingField = $state(false);

  const saturationPercent = $derived(Math.round(hsv.s * 100));
  const brightnessPercent = $derived(Math.round(hsv.v * 100));

  $effect(() => {
    const canonical = normalizeHexColor(value, draft);
    if (!open && canonical !== draft) {
      draft = canonical;
      lastCommitted = canonical;
      hexText = canonical;
      hsv = hexToHsv(canonical);
    }
  });

  onDestroy(() => {
    if (open && draft !== lastCommitted) oncommit(draft);
    if (open) signalOverlay(false);
  });

  function signalOverlay(nextOpen) {
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify({
      type: 'overlaystate',
      open: nextOpen,
    }));
  }

  function positionPicker() {
    const rect = button.getBoundingClientRect();
    const viewportPadding = 8;
    const left = Math.max(
      viewportPadding,
      Math.min(rect.right - PICKER_WIDTH, window.innerWidth - PICKER_WIDTH - viewportPadding),
    );
    const below = rect.bottom + PICKER_GAP;
    const above = rect.top - PICKER_HEIGHT - PICKER_GAP;
    opensAbove = below + PICKER_HEIGHT > window.innerHeight - viewportPadding;
    const top = opensAbove
      ? Math.max(viewportPadding, above)
      : Math.min(below, window.innerHeight - PICKER_HEIGHT - viewportPadding);
    pickerStyle = `top: ${top}px; left: ${left}px`;
  }

  async function showPicker() {
    const canonical = normalizeHexColor(value, draft);
    draft = canonical;
    lastCommitted = canonical;
    hexText = canonical;
    hsv = hexToHsv(canonical);
    positionPicker();
    open = true;
    signalOverlay(true);
    await tick();
    colorField?.focus({ preventScroll: true });
  }

  function commitDraft() {
    if (draft === lastCommitted) return;
    lastCommitted = draft;
    oncommit(draft);
  }

  function hidePicker({ commit = true, focusButton = false } = {}) {
    if (!open) return;
    draggingField = false;
    if (commit) {
      commitDraft();
    } else if (draft !== lastCommitted) {
      draft = lastCommitted;
      hexText = lastCommitted;
      hsv = hexToHsv(lastCommitted);
      onpreview(lastCommitted);
    }
    open = false;
    signalOverlay(false);
    if (focusButton) tick().then(() => button?.focus({ preventScroll: true }));
  }

  function toggle() {
    if (open) hidePicker();
    else showPicker();
  }

  function setHsv(next, commit = false) {
    hsv = {
      h: ((Number(next.h) || 0) % 360 + 360) % 360,
      s: Math.max(0, Math.min(1, Number(next.s) || 0)),
      v: Math.max(0, Math.min(1, Number(next.v) || 0)),
    };
    const color = hsvToHex(hsv);
    if (color !== draft) {
      draft = color;
      hexText = color;
      onpreview(color);
    }
    if (commit) commitDraft();
  }

  function setHex(color, commit = false) {
    const next = parseHexColor(color);
    if (!next) return false;
    hexText = next;
    if (next !== draft) {
      draft = next;
      hsv = hexToHsv(next);
      onpreview(next);
    }
    if (commit) commitDraft();
    return true;
  }

  function updateField(event) {
    const rect = colorField.getBoundingClientRect();
    setHsv({
      h: hsv.h,
      s: (event.clientX - rect.left) / rect.width,
      v: 1 - (event.clientY - rect.top) / rect.height,
    });
  }

  function fieldPointerDown(event) {
    if (event.button !== 0) return;
    draggingField = true;
    event.currentTarget.setPointerCapture(event.pointerId);
    updateField(event);
  }

  function fieldPointerMove(event) {
    if (draggingField) updateField(event);
  }

  function fieldPointerUp(event) {
    if (!draggingField) return;
    updateField(event);
    draggingField = false;
    commitDraft();
  }

  function fieldPointerCancel() {
    if (!draggingField) return;
    draggingField = false;
    commitDraft();
  }

  function fieldKeydown(event) {
    const increment = event.shiftKey ? 0.1 : 0.01;
    let next = null;
    if (event.key === 'ArrowLeft') next = { ...hsv, s: hsv.s - increment };
    else if (event.key === 'ArrowRight') next = { ...hsv, s: hsv.s + increment };
    else if (event.key === 'ArrowUp') next = { ...hsv, v: hsv.v + increment };
    else if (event.key === 'ArrowDown') next = { ...hsv, v: hsv.v - increment };
    if (!next) return;
    event.preventDefault();
    event.stopPropagation();
    setHsv(next, true);
  }

  function hexInput(event) {
    hexText = event.currentTarget.value.toUpperCase();
    setHex(hexText);
  }

  function settleHex() {
    if (!setHex(hexText, true)) hexText = draft;
  }

  function hexKeydown(event) {
    if (event.key === 'Enter') {
      event.stopPropagation();
      settleHex();
      event.currentTarget.select();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      hidePicker({ commit: false, focusButton: true });
    }
  }

  function windowPointerDown(event) {
    if (!open) return;
    const path = event.composedPath();
    if (!path.includes(button) && !path.includes(picker)) hidePicker();
  }

  function windowKeydown(event) {
    if (!open || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    hidePicker({ commit: false, focusButton: true });
  }

  function scrollAway(event) {
    if (open && !event.composedPath().includes(picker)) hidePicker();
  }

  function portal(node) {
    (document.querySelector('main.settings-shell') ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }

  function pickerTransition(_node, { shift }) {
    return {
      duration: 130,
      easing: cubicOut,
      css: (t) => `opacity: ${t}; transform: scale(${0.975 + 0.025 * t}) translateY(${shift * (1 - t)}px)`,
    };
  }
</script>

<svelte:window
  onpointerdowncapture={windowPointerDown}
  onkeydowncapture={windowKeydown}
  onscrollcapture={scrollAway}
  onresize={() => hidePicker()}
/>

<button
  bind:this={button}
  type="button"
  class="color-well"
  class:open
  aria-label={`${label}: ${draft}`}
  aria-haspopup="dialog"
  aria-expanded={open}
  onclick={toggle}
>
  <span class="well-swatch" style={`--swatch: ${draft}`}></span>
  <span class="well-hex">{draft}</span>
  <svg viewBox="0 0 10 10"><path d="m2.2 3.8 2.8 2.8 2.8-2.8"></path></svg>
</button>

{#if open}
  <div
    bind:this={picker}
    use:portal
    class="color-picker"
    class:above={opensAbove}
    style={pickerStyle}
    transition:pickerTransition={{ shift: opensAbove ? 2 : -2 }}
    role="dialog"
    aria-label={`${label} color picker`}
  >
    <div
      bind:this={colorField}
      class="color-field"
      role="slider"
      tabindex="0"
      aria-label="Saturation and brightness"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={brightnessPercent}
      aria-valuetext={`${saturationPercent}% saturation, ${brightnessPercent}% brightness`}
      style={`--hue: hsl(${hsv.h}deg 100% 50%); --x: ${hsv.s * 100}%; --y: ${(1 - hsv.v) * 100}%; --selected: ${draft}`}
      onpointerdown={fieldPointerDown}
      onpointermove={fieldPointerMove}
      onpointerup={fieldPointerUp}
      onpointercancel={fieldPointerCancel}
      onkeydown={fieldKeydown}
    >
      <span class="field-thumb" aria-hidden="true"></span>
    </div>

    <input
      class="hue-slider"
      type="range"
      min="0"
      max="359"
      step="1"
      value={hsv.h}
      aria-label="Hue"
      oninput={(event) => setHsv({ ...hsv, h: event.currentTarget.valueAsNumber })}
      onchange={commitDraft}
    />

    <div class="color-value">
      <span class="value-swatch" style={`--swatch: ${draft}`} aria-hidden="true"></span>
      <label for={`hex-${label.replaceAll(' ', '-').toLowerCase()}`}>Hex</label>
      <input
        id={`hex-${label.replaceAll(' ', '-').toLowerCase()}`}
        value={hexText}
        maxlength="7"
        spellcheck="false"
        autocomplete="off"
        aria-label={`${label} hex value`}
        oninput={hexInput}
        onblur={settleHex}
        onkeydown={hexKeydown}
      />
    </div>

    <div class="presets" aria-label="Color presets">
      {#each PRESETS as preset}
        <button
          type="button"
          class:selected={preset === draft}
          style={`--preset: ${preset}; --preset-indicator: ${preset === '#3A3A3C' || preset === '#000000' ? '#FFFFFFa0' : '#000000a0'}`}
          aria-label={preset}
          aria-pressed={preset === draft}
          onclick={() => setHex(preset, true)}
        ></button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .color-well {
    height: 26px;
    min-width: 112px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 0px 0 5px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    color: inherit;
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
    cursor: default;
    transition: border-color 120ms ease, background 120ms ease, box-shadow 120ms ease;
  }
  .color-well:hover, .color-well.open { background: rgba(255, 255, 255, 0.04); }
  .color-well:focus-visible, .color-well.open {
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .well-swatch, .value-swatch {
    background: var(--swatch);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.2), 0 0 0 0.5px rgba(0, 0, 0, 0.65);
  }
  .well-swatch { width: 16px; height: 16px; flex: 0 0 16px; border-radius: 3px; }
  .well-hex {
    color: var(--ink-hi);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 600;
    font-feature-settings: 'zero';
    letter-spacing: 0.03em;
    font-variant-numeric: tabular-nums;
  }
  .color-well svg {
    width: 11px;
    height: 11px;
    margin-left: 4px;
    margin-top: -1px;
    fill: none;
    stroke: var(--ink-lo);
    stroke-width: 1.35;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 120ms ease;
  }
  .color-well.open svg { transform: rotate(180deg); }

  .color-picker {
    position: fixed;
    z-index: 950;
    width: 278px;
    display: grid;
    gap: 11px;
    padding: 12px;
    border: 1px solid rgba(255, 255, 255, 0.11);
    border-radius: 11px;
    background: rgba(34, 35, 40, 0.96);
    backdrop-filter: blur(28px) saturate(1.25);
    -webkit-backdrop-filter: blur(28px) saturate(1.25);
    box-shadow:
      inset 0 0.5px 0 rgba(255, 255, 255, 0.1),
      0 18px 48px rgba(0, 0, 0, 0.46),
      0 3px 10px rgba(0, 0, 0, 0.34);
    transform-origin: 85% top;
  }
  .color-picker.above { transform-origin: 85% bottom; }
  .color-field {
    position: relative;
    width: 100%;
    height: 142px;
    overflow: hidden;
    border-radius: 7px;
    background-color: var(--hue);
    background-image:
      linear-gradient(to top, #000, transparent),
      linear-gradient(to right, #fff, transparent);
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.12),
      0 0 0 0.5px rgba(0, 0, 0, 0.65);
    cursor: crosshair;
    touch-action: none;
  }
  .color-field:focus-visible {
    outline: 0;
    box-shadow:
      0 0 0 3px var(--accent-soft),
      inset 0 0 0 1px rgba(255, 255, 255, 0.16),
      0 0 0 0.5px rgba(0, 0, 0, 0.65);
  }
  .field-thumb {
    position: absolute;
    left: var(--x);
    top: var(--y);
    width: 15px;
    height: 15px;
    border: 2px solid white;
    border-radius: 50%;
    background: var(--selected);
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.62), 0 2px 5px rgba(0, 0, 0, 0.42);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
  .hue-slider {
    width: 100%;
    height: 18px;
    margin: 0;
    appearance: none;
    -webkit-appearance: none;
    border: 0;
    outline: 0;
    border-radius: 9px;
    background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12), 0 0 0 0.5px rgba(0, 0, 0, 0.6);
    cursor: default;
  }
  .hue-slider::-webkit-slider-runnable-track { height: 18px; background: transparent; }
  .hue-slider::-webkit-slider-thumb {
    width: 10px;
    height: 22px;
    margin-top: -2px;
    appearance: none;
    -webkit-appearance: none;
    border: 2px solid white;
    border-radius: 5px;
    background: transparent;
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.62), 0 2px 5px rgba(0, 0, 0, 0.35);
  }
  .hue-slider:focus-visible::-webkit-slider-thumb {
    box-shadow: 0 0 0 3px var(--accent-soft), 0 0 0 1px rgba(0, 0, 0, 0.62);
  }
  .color-value {
    height: 32px;
    display: grid;
    grid-template-columns: 24px auto minmax(0, 1fr);
    align-items: center;
    gap: 8px;
  }
  .value-swatch { width: 24px; height: 24px; border-radius: 6px; }
  .color-value label {
    color: var(--ink);
    font-size: 11px;
    font-weight: 510;
  }
  .color-value input {
    min-width: 0;
    height: 26px;
    padding: 0 8px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    outline: 0;
    color: var(--ink-hi);
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
    font-family: var(--font-mono);
    font-size: 11.5px;
    font-weight: 600;
    font-feature-settings: 'zero';
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }
  .color-value input:focus {
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 8px;
    padding-top: 1px;
  }
  .presets button {
    position: relative;
    width: 24px;
    height: 24px;
    justify-self: center;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--preset);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18), 0 0 0 0.5px rgba(0, 0, 0, 0.7);
    cursor: default;
    transition: transform 100ms ease, box-shadow 100ms ease;
  }
  .presets button:hover { transform: scale(1.09); }
  .presets button.selected::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--preset-indicator);
    transform: translate(-50%, -50%);
  }
  .presets button:focus-visible {
    outline: 0;
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 0 0 1px rgba(255, 255, 255, 0.22);
  }
</style>
