<script>
  import ChangedDot from './ChangedDot.svelte';
  import { tip } from './tooltip.js';
  import wallUrl from '../../assets/outline-wall.webp';
  import dualPhotoUrl from '../../assets/outline-dual.webp';
  import glassPhotoUrl from '../../assets/outline-glass.webp';

  let {
    value = 'dual',
    hint = 'Outline drawn around the dock plate',
    group = 'Dock plate',
    // Photographed pills (Tooltip, Grid panel); the dock plate keeps its
    // drawn plate-with-icons thumbnails.
    photos = false,
    changed = false,
    baseline = undefined,
    onchange = () => {},
  } = $props();

  const OPTIONS = [
    { value: 'dual', label: 'Dual', hint: 'Classic dual outlines' },
    { value: 'glass', label: 'Glass', hint: 'Liquid glass' },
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
      <ChangedDot {changed} from={baseline} to={value} format={(v) => OPTIONS.find((o) => o.value === v)?.label ?? String(v)} onrestore={baseline === undefined ? null : (v) => onchange(v)} />
    </span>
    <small>{hint}</small>
  </div>

  <div class="outline-options" role="radiogroup" aria-label="{group} outline style">
    {#each OPTIONS as option, index}
      <button
        type="button"
        class="option"
        class:selected={value === option.value}
        role="radio"
        aria-checked={value === option.value}
        aria-label="{option.label} outline — {option.hint}"
        tabindex={value === option.value ? 0 : -1}
        use:tip={option.hint}
        onclick={() => choose(option.value)}
        onkeydown={(event) => keydown(event, index)}
      >
        <span class="thumb">
          {#if photos}
            <img src={option.value === 'glass' ? glassPhotoUrl : dualPhotoUrl} alt="" draggable="false" />
          {:else}
          <svg viewBox="0 0 120 68" aria-hidden="true">
            <defs>
              <clipPath id={'osr-plate-clip-' + option.value}>
                <rect x="19" y="41" width="82" height="22" rx="8" />
              </clipPath>
              <filter id={'osr-plate-blur-' + option.value} x="-20%" y="-20%" width="140%" height="140%">
                <feGaussianBlur stdDeviation="4" />
              </filter>
              {#if option.value === 'glass'}
                <!-- All four Figma inset shadows are plus-lighter: the 16px
                     #161616 pair is a faint additive bloom, not a dark fade. -->
                <linearGradient id="osr-glass-fade" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stop-color="#e4e4ea" stop-opacity="0.16" />
                  <stop offset="0.35" stop-color="#e4e4ea" stop-opacity="0" />
                  <stop offset="0.65" stop-color="#e4e4ea" stop-opacity="0" />
                  <stop offset="1" stop-color="#e4e4ea" stop-opacity="0.16" />
                </linearGradient>
                <!-- Additive #808080 over the dark plate reads whitish; SVG has
                     no plus-lighter, so bake the lightened result in. -->
                <linearGradient id="osr-glass-edge" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stop-color="#cfcfd4" stop-opacity="0.75" />
                  <stop offset="0.18" stop-color="#cfcfd4" stop-opacity="0" />
                  <stop offset="0.82" stop-color="#cfcfd4" stop-opacity="0" />
                  <stop offset="1" stop-color="#cfcfd4" stop-opacity="0.75" />
                </linearGradient>
              {/if}
            </defs>
            <!-- asset is pre-cropped to the thumb aspect, so slice = exact fill
                 and the blurred copy below lands pixel-aligned with it -->
            <image href={wallUrl} width="120" height="68" preserveAspectRatio="xMidYMid slice" />
            <g clip-path="url(#osr-plate-clip-{option.value})">
              <image
                href={wallUrl}
                width="120"
                height="68"
                preserveAspectRatio="xMidYMid slice"
                filter="url(#osr-plate-blur-{option.value})"
              />
            </g>
            {#if option.value === 'dual'}
              <!-- Faithful to draw_dual_outline: 1px opaque #121212 outer ring,
                   1px white inner ring one pixel inside (0.2 alpha in the real
                   plate; nudged up so it survives thumbnail scale). -->
              <rect x="19" y="41" width="82" height="22" rx="8" fill="rgba(70, 70, 70, 0.3)" stroke="#121212" stroke-width="0.7" />
              <rect x="20" y="42" width="80" height="20" rx="7" fill="none" stroke="rgba(255, 255, 255, 0.35)" stroke-width="1" />
            {:else}
              <rect x="19" y="41" width="82" height="22" rx="8" fill="rgba(16, 16, 16, 0.35)" stroke="rgba(0, 0, 0, 0.5)" stroke-width="1" />
              <rect x="19.5" y="41.5" width="81" height="21" rx="7.5" fill="url(#osr-glass-fade)" />
              <rect x="19.5" y="41.5" width="81" height="21" rx="7.5" fill="none" stroke="url(#osr-glass-edge)" stroke-width="1" />
            {/if}
            <g fill="rgba(255, 255, 255, 0.26)">
              <rect x="24" y="46" width="12" height="12" rx="3.5" />
              <rect x="39" y="46" width="12" height="12" rx="3.5" />
              <rect x="54" y="46" width="12" height="12" rx="3.5" />
              <rect x="69" y="46" width="12" height="12" rx="3.5" />
              <rect x="84" y="46" width="12" height="12" rx="3.5" />
            </g>
          </svg>
          {/if}
        </span>
        <span class="caption">{option.label}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .outline-style-row {
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    /* thumbnails make this row tall; pin the copy to the same top padding
       as the short rows instead of letting it float centered */
    align-items: start;
    gap: 16px;
    padding: 10px 16px 12px;
  }
  :global(.group > *) + .outline-style-row { border-top: 1px solid var(--hairline); }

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
  .row-copy small {
    overflow: hidden;
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .outline-options { display: flex; gap: 10px; }
  .option {
    display: grid;
    gap: 10px;
    justify-items: center;
    padding: 0;
    border: 0;
    color: inherit;
    background: transparent;
    cursor: default;
  }
  .thumb {
    position: relative;
    width: 120px;
    height: 68px;
    border-radius: 8px;
    overflow: hidden;
  }
  .thumb svg,
  .thumb img { display: block; width: 100%; height: 100%; }
  .thumb img { object-fit: cover; }
  /* hairline lives in an overlay: an inset box-shadow on .thumb itself would
     paint underneath the svg content */
  .thumb::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
    pointer-events: none;
    transition: box-shadow 140ms ease;
  }
  .option:hover .thumb::after { box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.22); }
  .option.selected .thumb::after { box-shadow: inset 0 0 0 2px var(--accent); }
  .option:focus { outline: 0; }
  .option:focus-visible .thumb::after {
    box-shadow: inset 0 0 0 2px var(--accent), 0 0 0 3px var(--accent-soft);
  }
  .caption {
    color: var(--ink-lo);
    font-size: 12px;
    font-weight: 510;
    transition: color 140ms ease;
  }
  .option.selected .caption { color: var(--ink-hi); }
</style>
