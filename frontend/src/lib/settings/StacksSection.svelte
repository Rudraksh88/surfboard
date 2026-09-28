<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import PopupRow from './PopupRow.svelte';
  import ColorRow from './ColorRow.svelte';
  import PlateRows from './PlateRows.svelte';
  import { tip } from './tooltip.js';
  import { settingsEqual } from '../settings-baseline.js';
  import {
    SELECTION_OPTIONS,
    gridGlassBaseline,
    matchesPlate,
    videoLimitKey,
    videoLimitValue,
    videoLimitOptions,
  } from '../stack-settings.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { stacks, baseline, baselinePlate, channel } = $props();

  const grid = $derived(stacks.grid);
  const baselineGrid = $derived(baseline.grid);
  const matching = $derived(matchesPlate(grid));
  const baselineMatching = $derived(matchesPlate(baselineGrid));
  const glassBaseline = $derived(gridGlassBaseline(baseline, baselinePlate));
  const gridChanged = $derived(!settingsEqual(grid, baselineGrid));

  const thumbnails = $derived(stacks.thumbnails);
  const baselineThumbnails = $derived(baseline.thumbnails);
  const thumbnailsChanged = $derived(!settingsEqual(thumbnails, baselineThumbnails));
  const video = $derived(stacks.video);
  const baselineVideo = $derived(baseline.video);
  const videoChanged = $derived(!settingsEqual(video, baselineVideo));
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

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Thumbnails</h2></div>
      <button class="ghost-button" disabled={!thumbnailsChanged} onclick={() => channel.reset({ target: 'thumbnails' })} use:tip={thumbnailsChanged ? 'Restore thumbnails baseline' : 'Thumbnails match the preset baseline'} aria-label="Restore thumbnails baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Thumbnail frames">
      <SliderRow label="Frame width" hint="Border around photo previews" value={thumbnails.frame_width} min={0} max={6} step={0.5} unit="px" changed={thumbnails.frame_width !== baselineThumbnails.frame_width} baseline={baselineThumbnails.frame_width} onpreview={(v) => channel.preview('thumbnails', 'frame_width', v)} oncommit={(v) => channel.commit('thumbnails', 'frame_width', v)} />
      <ColorRow label="Frame color" hint="Color of the photo border" value={thumbnails.frame_color} changed={thumbnails.frame_color !== baselineThumbnails.frame_color} baseline={baselineThumbnails.frame_color} onpreview={(v) => channel.preview('thumbnails', 'frame_color', v)} oncommit={(v) => channel.commit('thumbnails', 'frame_color', v)} />
      <SliderRow label="Frame opacity" hint="Strength of the photo border" value={thumbnails.frame_opacity} min={0} max={1} step={0.01} changed={thumbnails.frame_opacity !== baselineThumbnails.frame_opacity} baseline={baselineThumbnails.frame_opacity} onpreview={(v) => channel.preview('thumbnails', 'frame_opacity', v)} oncommit={(v) => channel.commit('thumbnails', 'frame_opacity', v)} />
      <SliderRow label="Corner radius" hint="Rounding of photo previews" value={thumbnails.corner_radius} min={0} max={16} step={0.5} unit="px" changed={thumbnails.corner_radius !== baselineThumbnails.corner_radius} baseline={baselineThumbnails.corner_radius} onpreview={(v) => channel.preview('thumbnails', 'corner_radius', v)} oncommit={(v) => channel.commit('thumbnails', 'corner_radius', v)} />
      <ToggleRow label="Drop shadow" hint="Shadow beneath photo and video previews" checked={thumbnails.shadow} changed={thumbnails.shadow !== baselineThumbnails.shadow} baseline={baselineThumbnails.shadow} onchange={(v) => channel.commit('thumbnails', 'shadow', v)} />
    </section>
    <p class="group-footnote">Frames and rounding apply to photos; videos keep their filmstrip.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Video previews</h2></div>
      <button class="ghost-button" disabled={!videoChanged} onclick={() => channel.reset({ target: 'video' })} use:tip={videoChanged ? 'Restore video previews baseline' : 'Video previews match the preset baseline'} aria-label="Restore video previews baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Video previews">
      <ToggleRow label="Video previews" hint="Show a frame from each video" checked={video.enabled} changed={video.enabled !== baselineVideo.enabled} baseline={baselineVideo.enabled} onchange={(v) => channel.commit('video', 'enabled', v)} />
      {#if video.enabled}
        <PopupRow label="Size limit" hint="Larger videos keep their icon" value={videoLimitKey(video.max_source_mb)} options={videoLimitOptions(video.max_source_mb)} changed={video.max_source_mb !== baselineVideo.max_source_mb} baseline={videoLimitKey(baselineVideo.max_source_mb)} onchange={(v) => channel.commit('video', 'max_source_mb', videoLimitValue(v))} />
      {/if}
    </section>
    <p class="group-footnote">Video frames need FFmpeg. With video previews off, videos show their file icon.</p>
  </div>
</div>
