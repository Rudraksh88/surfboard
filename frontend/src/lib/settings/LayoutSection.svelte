<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { layout, baseline, channel } = $props();

  const GROUPS = {
    icons: ['icon_size', 'auto_fit_icons', 'max_zoom', 'falloff_radius', 'tile_gap'],
    padding: ['side_padding', 'top_padding', 'bottom_padding', 'indicator_size', 'indicator_offset'],
    placement: ['floating_margin', 'reserved_top_clearance'],
  };
  const groupChanged = (fields) => fields.some((f) => layout[f] !== baseline[f]);
  const restoreGroup = (fields) =>
    channel.commitPatch(Object.fromEntries(fields.map((f) => [f, baseline[f]])));
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Icons</h2></div>
      <button class="ghost-button" disabled={!groupChanged(GROUPS.icons)} onclick={() => restoreGroup(GROUPS.icons)} use:tip={groupChanged(GROUPS.icons) ? 'Restore icon baseline' : 'Icons match the preset baseline'} aria-label="Restore icon baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Icon geometry">
      <SliderRow label="Icon size" hint="Resting tile and minimize target" value={layout.icon_size} min={24} max={96} step={1} unit="px" changed={layout.icon_size !== baseline.icon_size} baseline={baseline.icon_size} onpreview={(v) => channel.preview('icon_size', v)} oncommit={(v) => channel.commit('icon_size', v)} />
      <ToggleRow label="Automatically resize to fit" hint="Shrinks icons so a full dock stays on screen, even zoomed." checked={layout.auto_fit_icons} changed={layout.auto_fit_icons !== baseline.auto_fit_icons} baseline={baseline.auto_fit_icons} onchange={(v) => channel.commit('auto_fit_icons', v)} />
      <SliderRow label="Magnification" hint="Peak hover zoom" value={layout.max_zoom} min={1} max={2.5} step={0.05} unit="×" changed={layout.max_zoom !== baseline.max_zoom} baseline={baseline.max_zoom} onpreview={(v) => channel.preview('max_zoom', v)} oncommit={(v) => channel.commit('max_zoom', v)} />
      <SliderRow label="Zoom spread" hint="How far the zoom reaches from the cursor" value={layout.falloff_radius} min={40} max={400} step={5} unit="px" changed={layout.falloff_radius !== baseline.falloff_radius} baseline={baseline.falloff_radius} onpreview={(v) => channel.preview('falloff_radius', v)} oncommit={(v) => channel.commit('falloff_radius', v)} />
      <SliderRow label="Icon spacing" hint="Gap between resting tiles" value={layout.tile_gap} min={0} max={48} step={1} unit="px" changed={layout.tile_gap !== baseline.tile_gap} baseline={baseline.tile_gap} onpreview={(v) => channel.preview('tile_gap', v)} oncommit={(v) => channel.commit('tile_gap', v)} />
    </section>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Plate padding</h2></div>
      <button class="ghost-button" disabled={!groupChanged(GROUPS.padding)} onclick={() => restoreGroup(GROUPS.padding)} use:tip={groupChanged(GROUPS.padding) ? 'Restore padding baseline' : 'Padding matches the preset baseline'} aria-label="Restore padding baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Plate padding">
      <SliderRow label="Sides" hint="Clearance beside the icon row" value={layout.side_padding} min={0} max={64} step={1} unit="px" changed={layout.side_padding !== baseline.side_padding} baseline={baseline.side_padding} onpreview={(v) => channel.preview('side_padding', v)} oncommit={(v) => channel.commit('side_padding', v)} />
      <SliderRow label="Top" hint="Clearance above resting icons" value={layout.top_padding} min={0} max={64} step={1} unit="px" changed={layout.top_padding !== baseline.top_padding} baseline={baseline.top_padding} onpreview={(v) => channel.preview('top_padding', v)} oncommit={(v) => channel.commit('top_padding', v)} />
      <SliderRow label="Bottom" hint="Indicator and lower clearance" value={layout.bottom_padding} min={4} max={64} step={1} unit="px" changed={layout.bottom_padding !== baseline.bottom_padding} baseline={baseline.bottom_padding} onpreview={(v) => channel.preview('bottom_padding', v)} oncommit={(v) => channel.commit('bottom_padding', v)} />
      <SliderRow label="Indicator size" hint="Running dot diameter" value={layout.indicator_size} min={2} max={Math.min(12, layout.bottom_padding)} step={1} unit="px" changed={layout.indicator_size !== baseline.indicator_size} baseline={baseline.indicator_size} onpreview={(v) => channel.preview('indicator_size', v)} oncommit={(v) => channel.commit('indicator_size', v)} />
      <SliderRow label="Indicator offset" hint="Running dot distance from the edge" value={layout.indicator_offset} min={0} max={Math.max(0, layout.bottom_padding - layout.indicator_size)} step={1} unit="px" changed={layout.indicator_offset !== baseline.indicator_offset} baseline={baseline.indicator_offset} onpreview={(v) => channel.preview('indicator_offset', v)} oncommit={(v) => channel.commit('indicator_offset', v)} />
    </section>
    <p class="group-footnote">The plate, hit region, work-area strut, popup shelves, and minimize targets all derive from these values.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Screen placement</h2></div>
      <button class="ghost-button" disabled={!groupChanged(GROUPS.placement)} onclick={() => restoreGroup(GROUPS.placement)} use:tip={groupChanged(GROUPS.placement) ? 'Restore placement baseline' : 'Placement matches the preset baseline'} aria-label="Restore placement baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Screen placement">
      <SliderRow label="Floating margin" hint="Gap between plate and screen edge" value={layout.floating_margin} min={0} max={48} step={1} unit="px" changed={layout.floating_margin !== baseline.floating_margin} baseline={baseline.floating_margin} onpreview={(v) => channel.preview('floating_margin', v)} oncommit={(v) => channel.commit('floating_margin', v)} />
      <SliderRow label="Top clearance" hint="Extra reserved work area" value={layout.reserved_top_clearance} min={0} max={48} step={1} unit="px" changed={layout.reserved_top_clearance !== baseline.reserved_top_clearance} baseline={baseline.reserved_top_clearance} onpreview={(v) => channel.preview('reserved_top_clearance', v)} oncommit={(v) => channel.commit('reserved_top_clearance', v)} />
    </section>
  </div>
</div>
