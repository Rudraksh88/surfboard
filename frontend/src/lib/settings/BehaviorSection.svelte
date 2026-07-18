<script>
  import SliderRow from './SliderRow.svelte';
  import PopupRow from './PopupRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { behavior, baseline, dockMode, baselineDockMode, ondockmode, channel } = $props();

  const visibility = $derived(behavior.visibility);
  const baselineVisibility = $derived(baseline.visibility);
  const hides = $derived(visibility.mode === 'auto_hide' || visibility.mode === 'dodge_windows');
  const visibilityPreview = (field, value) =>
    channel.preview('visibility', { ...visibility, [field]: value });
  const visibilityCommit = (field, value) =>
    channel.commit('visibility', { ...visibility, [field]: value });
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Visibility</h2></div>
      <button class="ghost-button" onclick={() => channel.reset()} use:tip={'Restore behavior baseline'} aria-label="Restore behavior baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Dock visibility policy">
      <PopupRow
        label="Behavior mode"
        hint="How the dock shares the screen with windows"
        value={visibility.mode}
        options={[
          { value: 'always_visible', label: 'Always visible' },
          { value: 'on_top', label: 'Windows go below' },
          { value: 'dodge_windows', label: 'Dodge windows' },
          { value: 'auto_hide', label: 'Auto hide' },
        ]}
        onchange={(mode) => visibilityCommit('mode', mode)}
        changed={visibility.mode !== baselineVisibility.mode}
      />
      {#if hides}
        <SliderRow label="Edge span" hint="Width of the centered reveal target" value={visibility.edge_span_px} min={64} max={3840} step={16} unit="px" changed={visibility.edge_span_px !== baselineVisibility.edge_span_px} onpreview={(v) => visibilityPreview('edge_span_px', v)} oncommit={(v) => visibilityCommit('edge_span_px', v)} />
        <SliderRow label="Edge sensitivity" hint="Reveal target depth above the screen edge" value={visibility.edge_sensitivity_px} min={1} max={64} step={1} unit="px" changed={visibility.edge_sensitivity_px !== baselineVisibility.edge_sensitivity_px} onpreview={(v) => visibilityPreview('edge_sensitivity_px', v)} oncommit={(v) => visibilityCommit('edge_sensitivity_px', v)} />
        <SliderRow label="Reveal delay" hint="Time held at the edge before showing" value={visibility.reveal_delay_ms} min={0} max={2000} step={25} unit="ms" changed={visibility.reveal_delay_ms !== baselineVisibility.reveal_delay_ms} onpreview={(v) => visibilityPreview('reveal_delay_ms', v)} oncommit={(v) => visibilityCommit('reveal_delay_ms', v)} />
        <SliderRow label="Hide delay" hint="Grace period after leaving the dock" value={visibility.hide_delay_ms} min={0} max={5000} step={25} unit="ms" changed={visibility.hide_delay_ms !== baselineVisibility.hide_delay_ms} onpreview={(v) => visibilityPreview('hide_delay_ms', v)} oncommit={(v) => visibilityCommit('hide_delay_ms', v)} />
        {#if visibility.mode === 'dodge_windows'}
          <SliderRow label="Dodge clearance" hint="Extra gap kept clear around the dock" value={visibility.dodge_gap_px} min={0} max={64} step={1} unit="px" changed={visibility.dodge_gap_px !== baselineVisibility.dodge_gap_px} onpreview={(v) => visibilityPreview('dodge_gap_px', v)} oncommit={(v) => visibilityCommit('dodge_gap_px', v)} />
        {/if}
        <SliderRow label="Slide duration" hint="Time taken to reveal or hide" value={visibility.animation_ms} min={0} max={1000} step={10} unit="ms" changed={visibility.animation_ms !== baselineVisibility.animation_ms} onpreview={(v) => visibilityPreview('animation_ms', v)} oncommit={(v) => visibilityCommit('animation_ms', v)} />
        <ToggleRow label="Show while tuning" hint="Keep the dock revealed while this window is open" checked={visibility.settings_reveal} changed={visibility.settings_reveal !== baselineVisibility.settings_reveal} onchange={(v) => visibilityCommit('settings_reveal', v)} />
      {/if}
    </section>
    <p class="group-footnote">Always visible reserves workspace. The other modes let windows use the full screen.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Dock</h2></div>
    </header>
    <section class="group" aria-label="Dock style and launch feedback">
      <PopupRow
        label="Position on screen"
        hint="Relationship to the bottom edge"
        value={dockMode}
        options={[
          { value: 'floating', label: 'Floating' },
          { value: 'docked', label: 'Docked' },
        ]}
        onchange={ondockmode}
        changed={dockMode !== baselineDockMode}
      />
      <PopupRow
        label="Launch animation"
        hint="Feedback while an application starts"
        value={behavior.launch_animation}
        options={[
          { value: 'a', label: 'Double hop' },
          { value: 'c', label: 'Elastic' },
        ]}
        onchange={(mode) => channel.commit('launch_animation', mode)}
        changed={behavior.launch_animation !== baseline.launch_animation}
      />
    </section>
    <p class="group-footnote">Floating keeps a detached plate above the screen edge; Docked sits flush against it.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Timing</h2></div>
    </header>
    <section class="group" aria-label="Hover and popup timing">
      <SliderRow label="Hover intent" hint="Delay before magnification begins" value={behavior.hover_delay_ms} min={0} max={500} step={10} unit="ms" changed={behavior.hover_delay_ms !== baseline.hover_delay_ms} onpreview={(v) => channel.preview('hover_delay_ms', v)} oncommit={(v) => channel.commit('hover_delay_ms', v)} />
      <SliderRow label="Preview dwell" hint="Wait before window previews open" value={behavior.thumbnail_dwell_ms} min={0} max={1500} step={25} unit="ms" changed={behavior.thumbnail_dwell_ms !== baseline.thumbnail_dwell_ms} onpreview={(v) => channel.preview('thumbnail_dwell_ms', v)} oncommit={(v) => channel.commit('thumbnail_dwell_ms', v)} />
      <SliderRow label="Popup grace" hint="Time allowed to reach the preview" value={behavior.thumbnail_grace_ms} min={0} max={1000} step={25} unit="ms" changed={behavior.thumbnail_grace_ms !== baseline.thumbnail_grace_ms} onpreview={(v) => channel.preview('thumbnail_grace_ms', v)} oncommit={(v) => channel.commit('thumbnail_grace_ms', v)} />
    </section>
    <p class="group-footnote">Timing changes apply immediately, without restarting the dock.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Tooltips</h2></div>
    </header>
    <section class="group" aria-label="Icon tooltips">
      <ToggleRow label="Show tooltips" hint="Name labels above hovered icons" checked={behavior.tooltip_enabled} changed={behavior.tooltip_enabled !== baseline.tooltip_enabled} onchange={(v) => channel.commit('tooltip_enabled', v)} />
      {#if behavior.tooltip_enabled}
        <SliderRow label="Vertical offset" hint="Distance above the icons" value={behavior.tooltip_offset_px} min={-16} max={48} step={1} unit="px" changed={behavior.tooltip_offset_px !== baseline.tooltip_offset_px} onpreview={(v) => channel.preview('tooltip_offset_px', v)} oncommit={(v) => channel.commit('tooltip_offset_px', v)} />
      {/if}
    </section>
  </div>
</div>
