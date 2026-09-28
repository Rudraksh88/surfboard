<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import PopupRow from './PopupRow.svelte';
  import ColorRow from './ColorRow.svelte';
  import PlateRows from './PlateRows.svelte';
  import { tip } from './tooltip.js';
  import { settingsEqual } from '../settings-baseline.js';
  import { SELECTION_OPTIONS, gridGlassBaseline, matchesPlate } from '../stack-settings.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { stacks, baseline, baselinePlate, channel } = $props();

  const grid = $derived(stacks.grid);
  const baselineGrid = $derived(baseline.grid);
  const matching = $derived(matchesPlate(grid));
  const baselineMatching = $derived(matchesPlate(baselineGrid));
  const glassBaseline = $derived(gridGlassBaseline(baseline, baselinePlate));
  const gridChanged = $derived(!settingsEqual(grid, baselineGrid));
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Grid</h2></div>
      <button class="ghost-button" disabled={!gridChanged} onclick={() => channel.reset({ target: 'grid' })} use:tip={gridChanged ? 'Restore Grid baseline' : 'Grid matches the preset baseline'} aria-label="Restore Grid baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Grid appearance">
      <PopupRow label="Selection color" hint="Fill behind selected files and search text" value={grid.selection} options={SELECTION_OPTIONS} changed={grid.selection !== baselineGrid.selection} baseline={baselineGrid.selection} onchange={(v) => channel.commit('grid', 'selection', v)} />
      {#if grid.selection === 'custom'}
        <ColorRow label="Custom color" hint="Color of the selection fill" value={grid.selection_color} changed={grid.selection_color !== baselineGrid.selection_color} baseline={baselineGrid.selection_color} onpreview={(v) => channel.preview('grid', 'selection_color', v)} oncommit={(v) => channel.commit('grid', 'selection_color', v)} />
        <SliderRow label="Custom opacity" hint="Strength of the selection fill" value={grid.selection_opacity} min={0.05} max={1} step={0.01} changed={grid.selection_opacity !== baselineGrid.selection_opacity} baseline={baselineGrid.selection_opacity} onpreview={(v) => channel.preview('grid', 'selection_opacity', v)} oncommit={(v) => channel.commit('grid', 'selection_opacity', v)} />
      {/if}
      <ToggleRow label="Match dock plate" hint="Give the Grid panel the dock plate's glass" checked={matching} changed={matching !== baselineMatching} baseline={baselineMatching} onchange={(v) => channel.commit('grid', 'match_plate', v)} />
      {#if !matching}
        <PlateRows plate={grid.glass} baseline={glassBaseline} subject="Grid panel" group="Grid panel" outlineHint="Outline drawn around the Grid panel" blurRadius={false} onpreview={(field, v) => channel.preview('grid', 'glass', field, v)} oncommit={(field, v) => channel.commit('grid', 'glass', field, v)} />
      {/if}
    </section>
    <p class="group-footnote">Stacks pick up changes the next time they open. Turning off Match dock plate starts from the plate's current glass.</p>
  </div>
</div>
