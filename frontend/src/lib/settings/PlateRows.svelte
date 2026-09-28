<script>
  // The plate's glass rows: Appearance → Dock plate, and the Grid's own glass
  // under Settings → Stacks. The caller owns the patch paths.
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import ColorRow from './ColorRow.svelte';
  import OutlineStyleRow from './OutlineStyleRow.svelte';

  let {
    plate,
    baseline,
    subject = 'plate',
    group = 'Dock plate',
    outlineHint = 'Outline drawn around the dock plate',
    outlinePhotos = false,
    blurRadius = true,
    onpreview = () => {},
    oncommit = () => {},
  } = $props();
</script>

<ColorRow label="Background color" hint="Tint of the frosted {subject}" value={plate.background_color} changed={plate.background_color !== baseline.background_color} baseline={baseline.background_color} onpreview={(v) => onpreview('background_color', v)} oncommit={(v) => oncommit('background_color', v)} />
<SliderRow label="Background opacity" hint="Strength of the {subject} tint" value={plate.background_opacity} min={0} max={1} step={0.01} changed={plate.background_opacity !== baseline.background_opacity} baseline={baseline.background_opacity} onpreview={(v) => onpreview('background_opacity', v)} oncommit={(v) => oncommit('background_opacity', v)} />
<OutlineStyleRow hint={outlineHint} group={group} photos={outlinePhotos} value={plate.outline_style} changed={plate.outline_style !== baseline.outline_style} baseline={baseline.outline_style} onchange={(v) => oncommit('outline_style', v)} />
{#if plate.outline_style === 'dual'}
  <ColorRow label="Outer outline" hint="Dark edge around the {subject}" value={plate.outer_outline_color} changed={plate.outer_outline_color !== baseline.outer_outline_color} baseline={baseline.outer_outline_color} onpreview={(v) => onpreview('outer_outline_color', v)} oncommit={(v) => oncommit('outer_outline_color', v)} />
  <ColorRow label="Inner outline" hint="Light inset edge inside the {subject}" value={plate.inner_outline_color} changed={plate.inner_outline_color !== baseline.inner_outline_color} baseline={baseline.inner_outline_color} onpreview={(v) => onpreview('inner_outline_color', v)} oncommit={(v) => oncommit('inner_outline_color', v)} />
{:else}
  <SliderRow label="Soft glow reach" hint="How far the broad highlight extends inward" value={plate.glass_deep_depth} min={0} max={64} step={0.1} unit="px" changed={plate.glass_deep_depth !== baseline.glass_deep_depth} baseline={baseline.glass_deep_depth} onpreview={(v) => onpreview('glass_deep_depth', v)} oncommit={(v) => oncommit('glass_deep_depth', v)} />
  <SliderRow label="Soft glow intensity" hint="Brightness of the broad highlight" value={plate.glass_deep_light} min={0} max={1} step={0.001} changed={plate.glass_deep_light !== baseline.glass_deep_light} baseline={baseline.glass_deep_light} onpreview={(v) => onpreview('glass_deep_light', v)} oncommit={(v) => oncommit('glass_deep_light', v)} />
  <SliderRow label="Sharp rim reach" hint="How far the crisp highlight extends inward" value={plate.glass_rim_depth} min={0} max={12} step={0.1} unit="px" changed={plate.glass_rim_depth !== baseline.glass_rim_depth} baseline={baseline.glass_rim_depth} onpreview={(v) => onpreview('glass_rim_depth', v)} oncommit={(v) => oncommit('glass_rim_depth', v)} />
  <SliderRow label="Sharp rim intensity" hint="Brightness of the crisp highlight" value={plate.glass_rim_light} min={0} max={1} step={0.001} changed={plate.glass_rim_light !== baseline.glass_rim_light} baseline={baseline.glass_rim_light} onpreview={(v) => onpreview('glass_rim_light', v)} oncommit={(v) => oncommit('glass_rim_light', v)} />
  <SliderRow label="Outer edge width" hint="Thickness of the dark boundary ring" value={plate.glass_outer_width} min={0.25} max={3} step={0.05} unit="px" changed={plate.glass_outer_width !== baseline.glass_outer_width} baseline={baseline.glass_outer_width} onpreview={(v) => onpreview('glass_outer_width', v)} oncommit={(v) => oncommit('glass_outer_width', v)} />
  <SliderRow label="Outer edge opacity" hint="Strength of the dark boundary ring" value={plate.glass_outer_opacity} min={0} max={1} step={0.01} changed={plate.glass_outer_opacity !== baseline.glass_outer_opacity} baseline={baseline.glass_outer_opacity} onpreview={(v) => onpreview('glass_outer_opacity', v)} oncommit={(v) => oncommit('glass_outer_opacity', v)} />
  <ToggleRow label="Side emphasis" hint="Darker sides, softer top and bottom" checked={plate.glass_outer_plus_darker} changed={plate.glass_outer_plus_darker !== baseline.glass_outer_plus_darker} baseline={baseline.glass_outer_plus_darker} onchange={(v) => oncommit('glass_outer_plus_darker', v)} />
  {#if plate.glass_outer_plus_darker}
    <SliderRow label="Top & bottom" hint="Strength relative to the sides" value={plate.glass_outer_center_strength} min={0} max={1} step={0.01} changed={plate.glass_outer_center_strength !== baseline.glass_outer_center_strength} baseline={baseline.glass_outer_center_strength} onpreview={(v) => onpreview('glass_outer_center_strength', v)} oncommit={(v) => oncommit('glass_outer_center_strength', v)} />
    <SliderRow label="Corner reach" hint="How far the darker sides wrap" value={plate.glass_outer_corner_reach} min={0} max={1} step={0.01} changed={plate.glass_outer_corner_reach !== baseline.glass_outer_corner_reach} baseline={baseline.glass_outer_corner_reach} onpreview={(v) => onpreview('glass_outer_corner_reach', v)} oncommit={(v) => oncommit('glass_outer_corner_reach', v)} />
  {/if}
{/if}
<SliderRow label="Corner radius" hint="Rounding of the {subject}" value={plate.radius} min={1} max={64} step={0.5} unit="px" changed={plate.radius !== baseline.radius} baseline={baseline.radius} onpreview={(v) => onpreview('radius', v)} oncommit={(v) => oncommit('radius', v)} />
{#if blurRadius}
  <SliderRow label="Blur radius" hint="Compositor edge compensation" value={plate.blur_radius} min={1} max={64} step={0.5} unit="px" changed={plate.blur_radius !== baseline.blur_radius} baseline={baseline.blur_radius} onpreview={(v) => onpreview('blur_radius', v)} oncommit={(v) => oncommit('blur_radius', v)} />
{/if}
<SliderRow label="Squircle character" hint="Cubic corner handle K" value={plate.k} min={0.5523} max={0.95} step={0.005} changed={plate.k !== baseline.k} baseline={baseline.k} onpreview={(v) => onpreview('k', v)} oncommit={(v) => oncommit('k', v)} />
