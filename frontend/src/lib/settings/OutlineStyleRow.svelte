<script>
  import ChangedDot from './ChangedDot.svelte';

  let {
    value = 'dual',
    changed = false,
    onchange = () => {},
  } = $props();

  const OPTIONS = [
    { value: 'dual', label: 'Dual Outline', hint: 'Custom light and dark edges' },
    { value: 'glass', label: 'Glass', hint: 'Layered gradient edges' },
  ];

  function choose(next) {
    if (next !== value) onchange(next);
  }

  function keydown(event, index) {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) return;
    event.preventDefault();
    const direction = event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : 1;
    const nextIndex = (index + direction + OPTIONS.length) % OPTIONS.length;
    const buttons = event.currentTarget.parentElement?.querySelectorAll('[role="radio"]');
    buttons?.[nextIndex]?.focus();
    choose(OPTIONS[nextIndex].value);
  }
</script>

<div class="outline-style-row">
  <div class="row-copy">
    <span class="label-line">
      <span class="row-label">Outline style</span>
      <ChangedDot {changed} />
    </span>
    <small>Choose the edge treatment drawn around the dock plate</small>
  </div>

  <div class="outline-options" role="radiogroup" aria-label="Dock plate outline style">
    {#each OPTIONS as option, index}
      <button
        type="button"
        class:selected={value === option.value}
        role="radio"
        aria-checked={value === option.value}
        tabindex={value === option.value ? 0 : -1}
        onclick={() => choose(option.value)}
        onkeydown={(event) => keydown(event, index)}
      >
        <span class="radio-mark" aria-hidden="true"><i></i></span>
        <svg class="style-preview" viewBox="0 0 168 48" aria-hidden="true">
          {#if option.value === 'dual'}
            <rect x="5" y="7" width="158" height="34" rx="13" fill="rgba(13, 14, 18, 0.64)" stroke="#111216" stroke-width="2" />
            <rect x="7" y="9" width="154" height="30" rx="11" fill="none" stroke="rgba(255, 255, 255, 0.5)" stroke-width="1" />
          {:else}
            <defs>
              <!-- All four Figma inset shadows are plus-lighter: the 16px
                   #161616 pair is a faint additive bloom, not a dark fade. -->
              <linearGradient id="glass-preview-fade" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stop-color="#e4e4ea" stop-opacity="0.16" />
                <stop offset="0.35" stop-color="#e4e4ea" stop-opacity="0" />
                <stop offset="0.65" stop-color="#e4e4ea" stop-opacity="0" />
                <stop offset="1" stop-color="#e4e4ea" stop-opacity="0.16" />
              </linearGradient>
              <!-- Additive #808080 over the dark plate reads whitish; SVG has
                   no plus-lighter, so bake the lightened result in. -->
              <linearGradient id="glass-preview-edge" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stop-color="#cfcfd4" stop-opacity="0.75" />
                <stop offset="0.18" stop-color="#cfcfd4" stop-opacity="0" />
                <stop offset="0.82" stop-color="#cfcfd4" stop-opacity="0" />
                <stop offset="1" stop-color="#cfcfd4" stop-opacity="0.75" />
              </linearGradient>
            </defs>
            <rect x="5" y="7" width="158" height="34" rx="13" fill="rgba(77, 77, 77, 0.45)" stroke="rgba(0, 0, 0, 0.25)" stroke-width="1" />
            <rect x="5.5" y="7.5" width="157" height="33" rx="12.5" fill="url(#glass-preview-fade)" />
            <rect x="5.5" y="7.5" width="157" height="33" rx="12.5" fill="none" stroke="url(#glass-preview-edge)" stroke-width="1" />
          {/if}
        </svg>
        <span class="option-copy">
          <strong>{option.label}</strong>
          <small>{option.hint}</small>
        </span>
      </button>
    {/each}
  </div>
</div>

<style>
  .outline-style-row {
    display: grid;
    gap: 10px;
    padding: 10px 14px 12px;
  }
  :global(.group > *) + .outline-style-row { border-top: 1px solid var(--hairline); }
  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .label-line { min-width: 0; display: flex; align-items: center; gap: 7px; }
  .row-label {
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
  }
  .row-copy small {
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
  }
  .outline-options {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 9px;
  }
  .outline-options button {
    position: relative;
    min-width: 0;
    display: grid;
    gap: 6px;
    padding: 8px;
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 9px;
    color: var(--ink);
    background: rgba(0, 0, 0, 0.14);
    text-align: left;
    cursor: default;
    transition: border-color 140ms ease, background 140ms ease, box-shadow 140ms ease;
  }
  .outline-options button:hover { background: rgba(255, 255, 255, 0.035); }
  .outline-options button.selected {
    border-color: var(--accent-line);
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 0.5px rgba(90, 200, 250, 0.18);
  }
  .outline-options button:focus-visible {
    outline: 0;
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  .radio-mark {
    position: absolute;
    top: 7px;
    right: 7px;
    width: 12px;
    height: 12px;
    display: grid;
    place-items: center;
    border: 1px solid rgba(255, 255, 255, 0.28);
    border-radius: 50%;
    background: rgba(20, 21, 25, 0.78);
  }
  .radio-mark i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: transparent;
  }
  .selected .radio-mark { border-color: #5ac8fa; }
  .selected .radio-mark i { background: #5ac8fa; }
  .style-preview { width: 100%; height: 48px; display: block; }
  .option-copy { min-width: 0; display: grid; gap: 1px; padding: 0 2px 1px; }
  .option-copy strong {
    overflow: hidden;
    color: var(--ink-hi);
    font-size: 12px;
    line-height: 15px;
    font-weight: 560;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .option-copy small {
    overflow: hidden;
    color: var(--ink-lo);
    font-size: 10.5px;
    line-height: 13px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
