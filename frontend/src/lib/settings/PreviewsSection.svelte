<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { windowPreviews, baseline, previewSingleWindow, baselineSingleWindow, onsetsingle, onnavigate, channel } = $props();

  const SIZE_FIELDS = ['thumbnail_width', 'thumbnail_height', 'tile_gap', 'panel_padding'];
  const eligibilityChanged = $derived(previewSingleWindow !== baselineSingleWindow);
  const sizeChanged = $derived(SIZE_FIELDS.some((f) => windowPreviews[f] !== baseline[f]));
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Window previews</h2></div>
      <button class="ghost-button" disabled={!eligibilityChanged} onclick={() => onsetsingle(baselineSingleWindow)} use:tip={eligibilityChanged ? 'Restore eligibility baseline' : 'Eligibility matches the preset baseline'} aria-label="Restore eligibility baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Preview eligibility">
      <ToggleRow
        label="Single-window previews"
        hint="Show a popup even when an app has one window"
        checked={previewSingleWindow}
        changed={previewSingleWindow !== baselineSingleWindow} baseline={baselineSingleWindow}
        onchange={onsetsingle}
      />
    </section>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Popup size</h2></div>
      <button class="ghost-button" disabled={!sizeChanged} onclick={() => channel.commitPatch(Object.fromEntries(SIZE_FIELDS.map((f) => [f, baseline[f]])))} use:tip={sizeChanged ? 'Restore popup size baseline' : 'Popup size matches the preset baseline'} aria-label="Restore popup size baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Popup geometry">
      <SliderRow label="Thumbnail width" hint="Width of each captured window" value={windowPreviews.thumbnail_width} min={180} max={420} step={1} unit="px" changed={windowPreviews.thumbnail_width !== baseline.thumbnail_width} baseline={baseline.thumbnail_width} onpreview={(v) => channel.preview('thumbnail_width', v)} oncommit={(v) => channel.commit('thumbnail_width', v)} />
      <SliderRow label="Thumbnail height" hint="Height of each captured window" value={windowPreviews.thumbnail_height} min={100} max={280} step={1} unit="px" changed={windowPreviews.thumbnail_height !== baseline.thumbnail_height} baseline={baseline.thumbnail_height} onpreview={(v) => channel.preview('thumbnail_height', v)} oncommit={(v) => channel.commit('thumbnail_height', v)} />
      <SliderRow label="Tile spacing" hint="Gap between window previews" value={windowPreviews.tile_gap} min={0} max={40} step={1} unit="px" changed={windowPreviews.tile_gap !== baseline.tile_gap} baseline={baseline.tile_gap} onpreview={(v) => channel.preview('tile_gap', v)} oncommit={(v) => channel.commit('tile_gap', v)} />
      <SliderRow label="Panel padding" hint="Clearance around the popup content" value={windowPreviews.panel_padding} min={4} max={32} step={1} unit="px" changed={windowPreviews.panel_padding !== baseline.panel_padding} baseline={baseline.panel_padding} onpreview={(v) => channel.preview('panel_padding', v)} oncommit={(v) => channel.commit('panel_padding', v)} />
      <button class="link-row" onclick={() => onnavigate('behavior')}>
        <span class="row-copy">
          <strong>Popup timing…</strong>
          <small>Dwell and grace are set under Behavior</small>
        </span>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3 5 5-5 5"></path></svg>
      </button>
    </section>
    <p class="group-footnote">Open previews resize in place; new popups inherit the same values.</p>
  </div>
</div>

<style>
  .link-row {
    width: 100%;
    min-height: 42px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
    border: 0;
    color: inherit;
    background: transparent;
    text-align: left;
    cursor: default;
    /* same fade as the pop-up button (tailwind duration-200 ease-out) */
    transition: all 200ms cubic-bezier(0, 0, 0.2, 1);
  }
  :global(.group > *) + .link-row { border-top: 1px solid var(--hairline); }
  .link-row:hover { background: rgba(255, 255, 255, 0.035); }
  .row-copy { min-width: 0; display: grid; gap: 2px; }
  .link-row strong {
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .link-row small {
    overflow: hidden;
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .link-row svg { width: 13px; height: 13px; fill: none; stroke: var(--ink-lo); stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
</style>
