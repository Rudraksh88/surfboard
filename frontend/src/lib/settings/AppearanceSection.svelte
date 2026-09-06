<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import PopupRow from './PopupRow.svelte';
  import ColorRow from './ColorRow.svelte';
  import OutlineStyleRow from './OutlineStyleRow.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { surface, baseline, channel, behavior, behaviorBaseline, behaviorChannel } = $props();

  const plate = $derived(surface.plate);
  const tooltip = $derived(surface.tooltip);
  const iconShadow = $derived(surface.icon_shadow);
  const counterBadge = $derived(surface.counter_badge);
  const baselinePlate = $derived(baseline.plate);
  const baselineTooltip = $derived(baseline.tooltip);
  const baselineIconShadow = $derived(baseline.icon_shadow);
  const baselineCounterBadge = $derived(baseline.counter_badge);
  const plateChanged = $derived(JSON.stringify(plate) !== JSON.stringify(baselinePlate));
  const tooltipChanged = $derived(
    JSON.stringify(tooltip) !== JSON.stringify(baselineTooltip) ||
      behavior.tooltip_enabled !== behaviorBaseline.tooltip_enabled ||
      behavior.tooltip_offset_px !== behaviorBaseline.tooltip_offset_px,
  );
  function restoreTooltipGroup() {
    channel.reset({ target: 'tooltip' });
    if (
      behavior.tooltip_enabled !== behaviorBaseline.tooltip_enabled ||
      behavior.tooltip_offset_px !== behaviorBaseline.tooltip_offset_px
    ) {
      behaviorChannel.commitPatch({
        tooltip_enabled: behaviorBaseline.tooltip_enabled,
        tooltip_offset_px: behaviorBaseline.tooltip_offset_px,
      });
    }
  }
  const iconShadowChanged = $derived(JSON.stringify(iconShadow) !== JSON.stringify(baselineIconShadow));
  // The host caps type at the pill it has to fit inside; mirror that ceiling here
  // or the slider silently springs back whenever the badge is smaller than 22px.
  const badgeTextMax = $derived(Math.min(18, Math.max(9, counterBadge.size - 4)));
  const badgeAsteriskMax = $derived(counterBadge.size - 4);
  const counterBadgeChanged = $derived(
    JSON.stringify(counterBadge) !== JSON.stringify(baselineCounterBadge),
  );
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title">
        <h2>Dock plate</h2>
      </div>
      <button class="ghost-button" disabled={!plateChanged} onclick={() => channel.reset({ target: 'plate' })} use:tip={plateChanged ? 'Restore dock plate baseline' : 'Plate matches the preset baseline'} aria-label="Restore dock plate baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Dock plate surface">
      <ColorRow label="Background color" hint="Tint of the frosted plate" value={plate.background_color} changed={plate.background_color !== baselinePlate.background_color} baseline={baselinePlate.background_color} onpreview={(v) => channel.preview('plate', 'background_color', v)} oncommit={(v) => channel.commit('plate', 'background_color', v)} />
      <SliderRow label="Background opacity" hint="Strength of the plate tint" value={plate.background_opacity} min={0} max={1} step={0.01} changed={plate.background_opacity !== baselinePlate.background_opacity} baseline={baselinePlate.background_opacity} onpreview={(v) => channel.preview('plate', 'background_opacity', v)} oncommit={(v) => channel.commit('plate', 'background_opacity', v)} />
      <OutlineStyleRow value={plate.outline_style} changed={plate.outline_style !== baselinePlate.outline_style} baseline={baselinePlate.outline_style} onchange={(v) => channel.commit('plate', 'outline_style', v)} />
      {#if plate.outline_style === 'dual'}
        <ColorRow label="Outer outline" hint="Dark edge around the plate" value={plate.outer_outline_color} changed={plate.outer_outline_color !== baselinePlate.outer_outline_color} baseline={baselinePlate.outer_outline_color} onpreview={(v) => channel.preview('plate', 'outer_outline_color', v)} oncommit={(v) => channel.commit('plate', 'outer_outline_color', v)} />
        <ColorRow label="Inner outline" hint="Light inset edge inside the plate" value={plate.inner_outline_color} changed={plate.inner_outline_color !== baselinePlate.inner_outline_color} baseline={baselinePlate.inner_outline_color} onpreview={(v) => channel.preview('plate', 'inner_outline_color', v)} oncommit={(v) => channel.commit('plate', 'inner_outline_color', v)} />
      {:else}
        <SliderRow label="Soft glow reach" hint="How far the broad highlight extends inward" value={plate.glass_deep_depth} min={0} max={64} step={0.1} unit="px" changed={plate.glass_deep_depth !== baselinePlate.glass_deep_depth} baseline={baselinePlate.glass_deep_depth} onpreview={(v) => channel.preview('plate', 'glass_deep_depth', v)} oncommit={(v) => channel.commit('plate', 'glass_deep_depth', v)} />
        <SliderRow label="Soft glow intensity" hint="Brightness of the broad highlight" value={plate.glass_deep_light} min={0} max={1} step={0.001} changed={plate.glass_deep_light !== baselinePlate.glass_deep_light} baseline={baselinePlate.glass_deep_light} onpreview={(v) => channel.preview('plate', 'glass_deep_light', v)} oncommit={(v) => channel.commit('plate', 'glass_deep_light', v)} />
        <SliderRow label="Sharp rim reach" hint="How far the crisp highlight extends inward" value={plate.glass_rim_depth} min={0} max={12} step={0.1} unit="px" changed={plate.glass_rim_depth !== baselinePlate.glass_rim_depth} baseline={baselinePlate.glass_rim_depth} onpreview={(v) => channel.preview('plate', 'glass_rim_depth', v)} oncommit={(v) => channel.commit('plate', 'glass_rim_depth', v)} />
        <SliderRow label="Sharp rim intensity" hint="Brightness of the crisp highlight" value={plate.glass_rim_light} min={0} max={1} step={0.001} changed={plate.glass_rim_light !== baselinePlate.glass_rim_light} baseline={baselinePlate.glass_rim_light} onpreview={(v) => channel.preview('plate', 'glass_rim_light', v)} oncommit={(v) => channel.commit('plate', 'glass_rim_light', v)} />
        <SliderRow label="Outer edge width" hint="Thickness of the dark boundary ring" value={plate.glass_outer_width} min={0.25} max={3} step={0.05} unit="px" changed={plate.glass_outer_width !== baselinePlate.glass_outer_width} baseline={baselinePlate.glass_outer_width} onpreview={(v) => channel.preview('plate', 'glass_outer_width', v)} oncommit={(v) => channel.commit('plate', 'glass_outer_width', v)} />
        <SliderRow label="Outer edge opacity" hint="Strength of the dark boundary ring" value={plate.glass_outer_opacity} min={0} max={1} step={0.01} changed={plate.glass_outer_opacity !== baselinePlate.glass_outer_opacity} baseline={baselinePlate.glass_outer_opacity} onpreview={(v) => channel.preview('plate', 'glass_outer_opacity', v)} oncommit={(v) => channel.commit('plate', 'glass_outer_opacity', v)} />
        <ToggleRow label="Side emphasis" hint="Darker sides, softer top and bottom" checked={plate.glass_outer_plus_darker} changed={plate.glass_outer_plus_darker !== baselinePlate.glass_outer_plus_darker} baseline={baselinePlate.glass_outer_plus_darker} onchange={(v) => channel.commit('plate', 'glass_outer_plus_darker', v)} />
        {#if plate.glass_outer_plus_darker}
          <SliderRow label="Top & bottom" hint="Strength relative to the sides" value={plate.glass_outer_center_strength} min={0} max={1} step={0.01} changed={plate.glass_outer_center_strength !== baselinePlate.glass_outer_center_strength} baseline={baselinePlate.glass_outer_center_strength} onpreview={(v) => channel.preview('plate', 'glass_outer_center_strength', v)} oncommit={(v) => channel.commit('plate', 'glass_outer_center_strength', v)} />
          <SliderRow label="Corner reach" hint="How far the darker sides wrap" value={plate.glass_outer_corner_reach} min={0} max={1} step={0.01} changed={plate.glass_outer_corner_reach !== baselinePlate.glass_outer_corner_reach} baseline={baselinePlate.glass_outer_corner_reach} onpreview={(v) => channel.preview('plate', 'glass_outer_corner_reach', v)} oncommit={(v) => channel.commit('plate', 'glass_outer_corner_reach', v)} />
        {/if}
      {/if}
      <SliderRow label="Corner radius" hint="Rounding of the plate" value={plate.radius} min={1} max={64} step={0.5} unit="px" changed={plate.radius !== baselinePlate.radius} baseline={baselinePlate.radius} onpreview={(v) => channel.preview('plate', 'radius', v)} oncommit={(v) => channel.commit('plate', 'radius', v)} />
      <SliderRow label="Blur radius" hint="Compositor edge compensation" value={plate.blur_radius} min={1} max={64} step={0.5} unit="px" changed={plate.blur_radius !== baselinePlate.blur_radius} baseline={baselinePlate.blur_radius} onpreview={(v) => channel.preview('plate', 'blur_radius', v)} oncommit={(v) => channel.commit('plate', 'blur_radius', v)} />
      <SliderRow label="Squircle character" hint="Cubic corner handle K" value={plate.k} min={0.5523} max={0.95} step={0.005} changed={plate.k !== baselinePlate.k} baseline={baselinePlate.k} onpreview={(v) => channel.preview('plate', 'k', v)} oncommit={(v) => channel.commit('plate', 'k', v)} />
    </section>
    <p class="group-footnote">The squircle glass behind the icon row. Changes preview on the real dock immediately and save automatically.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Icon shadows</h2></div>
      <button class="ghost-button" disabled={!iconShadowChanged} onclick={() => channel.reset({ target: 'iconshadow' })} use:tip={iconShadowChanged ? 'Restore icon shadow baseline' : 'Icon shadows match the preset baseline'} aria-label="Restore icon shadow baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Icon shadow appearance">
      <ToggleRow label="Icon shadows" hint="Add depth beneath application icons" checked={iconShadow.enabled} changed={iconShadow.enabled !== baselineIconShadow.enabled} baseline={baselineIconShadow.enabled} onchange={(v) => channel.commit('icon_shadow', 'enabled', v)} />
      <ColorRow label="Shadow color" hint="Shared tint for both shadow layers" value={iconShadow.color} changed={iconShadow.color !== baselineIconShadow.color} baseline={baselineIconShadow.color} onpreview={(v) => channel.preview('icon_shadow', 'color', v)} oncommit={(v) => channel.commit('icon_shadow', 'color', v)} />
      <SliderRow label="Key offset" hint="Vertical position of the main shadow" value={iconShadow.key_offset_y} min={-16} max={24} step={1} unit="px" changed={iconShadow.key_offset_y !== baselineIconShadow.key_offset_y} baseline={baselineIconShadow.key_offset_y} onpreview={(v) => channel.preview('icon_shadow', 'key_offset_y', v)} oncommit={(v) => channel.commit('icon_shadow', 'key_offset_y', v)} />
      <SliderRow label="Key blur" hint="Softness of the main shadow" value={iconShadow.key_blur} min={0} max={32} step={1} unit="px" changed={iconShadow.key_blur !== baselineIconShadow.key_blur} baseline={baselineIconShadow.key_blur} onpreview={(v) => channel.preview('icon_shadow', 'key_blur', v)} oncommit={(v) => channel.commit('icon_shadow', 'key_blur', v)} />
      <SliderRow label="Key opacity" hint="Strength of the main shadow" value={iconShadow.key_opacity} min={0} max={1} step={0.01} changed={iconShadow.key_opacity !== baselineIconShadow.key_opacity} baseline={baselineIconShadow.key_opacity} onpreview={(v) => channel.preview('icon_shadow', 'key_opacity', v)} oncommit={(v) => channel.commit('icon_shadow', 'key_opacity', v)} />
      <SliderRow label="Ambient offset" hint="Vertical position of the close shadow" value={iconShadow.ambient_offset_y} min={-16} max={24} step={1} unit="px" changed={iconShadow.ambient_offset_y !== baselineIconShadow.ambient_offset_y} baseline={baselineIconShadow.ambient_offset_y} onpreview={(v) => channel.preview('icon_shadow', 'ambient_offset_y', v)} oncommit={(v) => channel.commit('icon_shadow', 'ambient_offset_y', v)} />
      <SliderRow label="Ambient blur" hint="Softness of the close shadow" value={iconShadow.ambient_blur} min={0} max={32} step={1} unit="px" changed={iconShadow.ambient_blur !== baselineIconShadow.ambient_blur} baseline={baselineIconShadow.ambient_blur} onpreview={(v) => channel.preview('icon_shadow', 'ambient_blur', v)} oncommit={(v) => channel.commit('icon_shadow', 'ambient_blur', v)} />
      <SliderRow label="Ambient opacity" hint="Strength of the close shadow" value={iconShadow.ambient_opacity} min={0} max={1} step={0.01} changed={iconShadow.ambient_opacity !== baselineIconShadow.ambient_opacity} baseline={baselineIconShadow.ambient_opacity} onpreview={(v) => channel.preview('icon_shadow', 'ambient_opacity', v)} oncommit={(v) => channel.commit('icon_shadow', 'ambient_opacity', v)} />
    </section>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Counter badges</h2></div>
      <button class="ghost-button" disabled={!counterBadgeChanged} onclick={() => channel.reset({ target: 'counterbadge' })} use:tip={counterBadgeChanged ? 'Restore counter badge baseline' : 'Counter badges match the preset baseline'} aria-label="Restore counter badge baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Counter badge appearance">
      <ToggleRow label="Show badges" hint="Mark icons with multiple open windows" checked={counterBadge.enabled} changed={counterBadge.enabled !== baselineCounterBadge.enabled} baseline={baselineCounterBadge.enabled} onchange={(v) => channel.commit('counter_badge', 'enabled', v)} />
      {#if counterBadge.enabled}
        <PopupRow
          label="Badge label"
          hint="None keeps the badge without text"
          value={counterBadge.label}
          options={[
            { value: 'count', label: 'Count' },
            { value: 'asterisk', label: 'Asterisk (*)' },
            { value: 'none', label: 'None' },
          ]}
          changed={counterBadge.label !== baselineCounterBadge.label}
          baseline={baselineCounterBadge.label}
          onchange={(v) => channel.commit('counter_badge', 'label', v)}
        />
        <SliderRow label="Badge size" hint="Minimum diameter of the badge" value={counterBadge.size} min={16} max={36} step={1} unit="px" changed={counterBadge.size !== baselineCounterBadge.size} baseline={baselineCounterBadge.size} onpreview={(v) => channel.preview('counter_badge', 'size', v)} oncommit={(v) => channel.commit('counter_badge', 'size', v)} />
        {#if counterBadge.label === 'asterisk'}
          <SliderRow label="Asterisk size" hint="SVG size inside the circular badge" value={counterBadge.asterisk_size} min={6} max={badgeAsteriskMax} step={1} unit="px" changed={counterBadge.asterisk_size !== baselineCounterBadge.asterisk_size} baseline={baselineCounterBadge.asterisk_size} onpreview={(v) => channel.preview('counter_badge', 'asterisk_size', v)} oncommit={(v) => channel.commit('counter_badge', 'asterisk_size', v)} />
        {:else if counterBadge.label === 'count'}
          <SliderRow label="Text size" hint="Size of the badge label" value={counterBadge.font_size} min={9} max={badgeTextMax} step={1} unit="px" changed={counterBadge.font_size !== baselineCounterBadge.font_size} baseline={baselineCounterBadge.font_size} onpreview={(v) => channel.preview('counter_badge', 'font_size', v)} oncommit={(v) => channel.commit('counter_badge', 'font_size', v)} />
        {/if}
        <ColorRow label="Background color" hint="Fill inside the badge" value={counterBadge.background_color} changed={counterBadge.background_color !== baselineCounterBadge.background_color} baseline={baselineCounterBadge.background_color} onpreview={(v) => channel.preview('counter_badge', 'background_color', v)} oncommit={(v) => channel.commit('counter_badge', 'background_color', v)} />
        {#if counterBadge.label !== 'none'}
          <ColorRow label="Text color" hint="Color of the badge label" value={counterBadge.text_color} changed={counterBadge.text_color !== baselineCounterBadge.text_color} baseline={baselineCounterBadge.text_color} onpreview={(v) => channel.preview('counter_badge', 'text_color', v)} oncommit={(v) => channel.commit('counter_badge', 'text_color', v)} />
        {/if}
        <ColorRow label="Outline color" hint="Edge around the badge" value={counterBadge.outline_color} changed={counterBadge.outline_color !== baselineCounterBadge.outline_color} baseline={baselineCounterBadge.outline_color} onpreview={(v) => channel.preview('counter_badge', 'outline_color', v)} oncommit={(v) => channel.commit('counter_badge', 'outline_color', v)} />
      {/if}
    </section>
    <p class="group-footnote">Badges magnify with their icon using the same animation frame and scale.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title">
        <h2>Tooltip</h2>
      </div>
      <button class="ghost-button" disabled={!tooltipChanged} onclick={restoreTooltipGroup} use:tip={tooltipChanged ? 'Restore tooltip baseline' : 'Tooltip matches the preset baseline'} aria-label="Restore tooltip baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Tooltip surface">
      <ToggleRow label="Show tooltips" hint="Name labels above hovered icons" checked={behavior.tooltip_enabled} changed={behavior.tooltip_enabled !== behaviorBaseline.tooltip_enabled} baseline={behaviorBaseline.tooltip_enabled} onchange={(v) => behaviorChannel.commit('tooltip_enabled', v)} />
      {#if behavior.tooltip_enabled}
        <SliderRow label="Vertical offset" hint="Distance above the icons" value={behavior.tooltip_offset_px} min={-16} max={48} step={1} unit="px" changed={behavior.tooltip_offset_px !== behaviorBaseline.tooltip_offset_px} baseline={behaviorBaseline.tooltip_offset_px} onpreview={(v) => behaviorChannel.preview('tooltip_offset_px', v)} oncommit={(v) => behaviorChannel.commit('tooltip_offset_px', v)} />
      {/if}
      <ColorRow label="Background color" hint="Tint of the frosted tooltip" value={tooltip.background_color} changed={tooltip.background_color !== baselineTooltip.background_color} baseline={baselineTooltip.background_color} onpreview={(v) => channel.preview('tooltip', 'background_color', v)} oncommit={(v) => channel.commit('tooltip', 'background_color', v)} />
      <SliderRow label="Background opacity" hint="Strength of the tooltip tint" value={tooltip.background_opacity} min={0} max={1} step={0.01} changed={tooltip.background_opacity !== baselineTooltip.background_opacity} baseline={baselineTooltip.background_opacity} onpreview={(v) => channel.preview('tooltip', 'background_opacity', v)} oncommit={(v) => channel.commit('tooltip', 'background_opacity', v)} />
      <OutlineStyleRow value={tooltip.outline_style} changed={tooltip.outline_style !== baselineTooltip.outline_style} baseline={baselineTooltip.outline_style} onchange={(v) => channel.commit('tooltip', 'outline_style', v)} />
      {#if tooltip.outline_style === 'dual'}
        <ColorRow label="Outer outline" hint="Dark edge around the tooltip" value={tooltip.outer_outline_color} changed={tooltip.outer_outline_color !== baselineTooltip.outer_outline_color} baseline={baselineTooltip.outer_outline_color} onpreview={(v) => channel.preview('tooltip', 'outer_outline_color', v)} oncommit={(v) => channel.commit('tooltip', 'outer_outline_color', v)} />
        <ColorRow label="Inner outline" hint="Light inset edge inside the tooltip" value={tooltip.inner_outline_color} changed={tooltip.inner_outline_color !== baselineTooltip.inner_outline_color} baseline={baselineTooltip.inner_outline_color} onpreview={(v) => channel.preview('tooltip', 'inner_outline_color', v)} oncommit={(v) => channel.commit('tooltip', 'inner_outline_color', v)} />
      {:else}
        <SliderRow label="Soft glow reach" hint="How far the broad tooltip highlight extends inward" value={tooltip.glass_deep_depth} min={0} max={64} step={0.1} unit="px" changed={tooltip.glass_deep_depth !== baselineTooltip.glass_deep_depth} baseline={baselineTooltip.glass_deep_depth} onpreview={(v) => channel.preview('tooltip', 'glass_deep_depth', v)} oncommit={(v) => channel.commit('tooltip', 'glass_deep_depth', v)} />
        <SliderRow label="Soft glow intensity" hint="Brightness of the broad tooltip highlight" value={tooltip.glass_deep_light} min={0} max={1} step={0.001} changed={tooltip.glass_deep_light !== baselineTooltip.glass_deep_light} baseline={baselineTooltip.glass_deep_light} onpreview={(v) => channel.preview('tooltip', 'glass_deep_light', v)} oncommit={(v) => channel.commit('tooltip', 'glass_deep_light', v)} />
        <SliderRow label="Sharp rim reach" hint="How far the crisp tooltip highlight extends inward" value={tooltip.glass_rim_depth} min={0} max={12} step={0.1} unit="px" changed={tooltip.glass_rim_depth !== baselineTooltip.glass_rim_depth} baseline={baselineTooltip.glass_rim_depth} onpreview={(v) => channel.preview('tooltip', 'glass_rim_depth', v)} oncommit={(v) => channel.commit('tooltip', 'glass_rim_depth', v)} />
        <SliderRow label="Sharp rim intensity" hint="Brightness of the crisp tooltip highlight" value={tooltip.glass_rim_light} min={0} max={1} step={0.001} changed={tooltip.glass_rim_light !== baselineTooltip.glass_rim_light} baseline={baselineTooltip.glass_rim_light} onpreview={(v) => channel.preview('tooltip', 'glass_rim_light', v)} oncommit={(v) => channel.commit('tooltip', 'glass_rim_light', v)} />
        <SliderRow label="Outer edge width" hint="Thickness of the tooltip's dark boundary" value={tooltip.glass_outer_width} min={0.25} max={3} step={0.05} unit="px" changed={tooltip.glass_outer_width !== baselineTooltip.glass_outer_width} baseline={baselineTooltip.glass_outer_width} onpreview={(v) => channel.preview('tooltip', 'glass_outer_width', v)} oncommit={(v) => channel.commit('tooltip', 'glass_outer_width', v)} />
        <SliderRow label="Outer edge opacity" hint="Strength of the tooltip's dark boundary" value={tooltip.glass_outer_opacity} min={0} max={1} step={0.01} changed={tooltip.glass_outer_opacity !== baselineTooltip.glass_outer_opacity} baseline={baselineTooltip.glass_outer_opacity} onpreview={(v) => channel.preview('tooltip', 'glass_outer_opacity', v)} oncommit={(v) => channel.commit('tooltip', 'glass_outer_opacity', v)} />
        <ToggleRow label="Side emphasis" hint="Darker sides, softer top and bottom" checked={tooltip.glass_outer_plus_darker} changed={tooltip.glass_outer_plus_darker !== baselineTooltip.glass_outer_plus_darker} baseline={baselineTooltip.glass_outer_plus_darker} onchange={(v) => channel.commit('tooltip', 'glass_outer_plus_darker', v)} />
        {#if tooltip.glass_outer_plus_darker}
          <SliderRow label="Top & bottom" hint="Strength relative to the sides" value={tooltip.glass_outer_center_strength} min={0} max={1} step={0.01} changed={tooltip.glass_outer_center_strength !== baselineTooltip.glass_outer_center_strength} baseline={baselineTooltip.glass_outer_center_strength} onpreview={(v) => channel.preview('tooltip', 'glass_outer_center_strength', v)} oncommit={(v) => channel.commit('tooltip', 'glass_outer_center_strength', v)} />
          <SliderRow label="Corner reach" hint="How far the darker sides wrap" value={tooltip.glass_outer_corner_reach} min={0} max={1} step={0.01} changed={tooltip.glass_outer_corner_reach !== baselineTooltip.glass_outer_corner_reach} baseline={baselineTooltip.glass_outer_corner_reach} onpreview={(v) => channel.preview('tooltip', 'glass_outer_corner_reach', v)} oncommit={(v) => channel.commit('tooltip', 'glass_outer_corner_reach', v)} />
        {/if}
      {/if}
      <SliderRow label="Horizontal padding" hint="Space beside the tooltip label" value={tooltip.padding_x} min={0} max={48} step={1} unit="px" changed={tooltip.padding_x !== baselineTooltip.padding_x} baseline={baselineTooltip.padding_x} onpreview={(v) => channel.preview('tooltip', 'padding_x', v)} oncommit={(v) => channel.commit('tooltip', 'padding_x', v)} />
      <SliderRow label="Vertical padding" hint="Space above and below the label" value={tooltip.padding_y} min={0} max={24} step={1} unit="px" changed={tooltip.padding_y !== baselineTooltip.padding_y} baseline={baselineTooltip.padding_y} onpreview={(v) => channel.preview('tooltip', 'padding_y', v)} oncommit={(v) => channel.commit('tooltip', 'padding_y', v)} />
      {#if tooltip.outline_style === 'glass'}
        <SliderRow label="Body radius" hint="Corner radius of the squircle label body" value={tooltip.glass_radius} min={0.5} max={32} step={0.5} unit="px" changed={tooltip.glass_radius !== baselineTooltip.glass_radius} baseline={baselineTooltip.glass_radius} onpreview={(v) => channel.preview('tooltip', 'glass_radius', v)} oncommit={(v) => channel.commit('tooltip', 'glass_radius', v)} />
        <SliderRow label="Squircle character" hint="Cubic corner handle K for the Glass body" value={tooltip.k} min={0.5523} max={0.95} step={0.005} changed={tooltip.k !== baselineTooltip.k} baseline={baselineTooltip.k} onpreview={(v) => channel.preview('tooltip', 'k', v)} oncommit={(v) => channel.commit('tooltip', 'k', v)} />
      {:else}
        <SliderRow label="Body radius" hint="Rounded label body" value={tooltip.radius} min={0.5} max={32} step={0.5} unit="px" changed={tooltip.radius !== baselineTooltip.radius} baseline={baselineTooltip.radius} onpreview={(v) => channel.preview('tooltip', 'radius', v)} oncommit={(v) => channel.commit('tooltip', 'radius', v)} />
      {/if}
      <SliderRow label="Arrow height" hint="Tip projection below body; zero hides the arrow" value={tooltip.arrow_height} min={0} max={32} step={0.5} unit="px" changed={tooltip.arrow_height !== baselineTooltip.arrow_height} baseline={baselineTooltip.arrow_height} onpreview={(v) => channel.preview('tooltip', 'arrow_height', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_height', v)} />
      <SliderRow label="Arrow half-width" hint="Half of the arrow base" value={tooltip.arrow_half} min={0.5} max={32} step={0.1} unit="px" changed={tooltip.arrow_half !== baselineTooltip.arrow_half} baseline={baselineTooltip.arrow_half} onpreview={(v) => channel.preview('tooltip', 'arrow_half', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_half', v)} />
      <SliderRow label="Shoulder rounding" hint="Body transition; shares the arrow flank with tip rounding" value={tooltip.shoulder} min={0} max={32} step={0.1} unit="px" changed={tooltip.shoulder !== baselineTooltip.shoulder} baseline={baselineTooltip.shoulder} onpreview={(v) => channel.preview('tooltip', 'shoulder', v)} oncommit={(v) => channel.commit('tooltip', 'shoulder', v)} />
      <SliderRow label="Tip rounding" hint="Tip curve; shares the arrow flank with shoulder rounding" value={tooltip.tip_radius} min={0} max={32} step={0.1} unit="px" changed={tooltip.tip_radius !== baselineTooltip.tip_radius} baseline={baselineTooltip.tip_radius} onpreview={(v) => channel.preview('tooltip', 'tip_radius', v)} oncommit={(v) => channel.commit('tooltip', 'tip_radius', v)} />
      <SliderRow label="Blur inset" hint="Mask alignment compensation" value={tooltip.inset} min={0} max={8} step={0.1} unit="px" changed={tooltip.inset !== baselineTooltip.inset} baseline={baselineTooltip.inset} onpreview={(v) => channel.preview('tooltip', 'inset', v)} oncommit={(v) => channel.commit('tooltip', 'inset', v)} />
      <SliderRow label="Edge feather" hint="Antialiased edge coverage" value={tooltip.feather} min={0.25} max={4} step={0.05} changed={tooltip.feather !== baselineTooltip.feather} baseline={baselineTooltip.feather} onpreview={(v) => channel.preview('tooltip', 'feather', v)} oncommit={(v) => channel.commit('tooltip', 'feather', v)} />
    </section>
    <p class="group-footnote">The pointed label shown above hovered dock icons. Its Dual / Glass style and tuning are independent from the dock plate.</p>
  </div>
</div>
