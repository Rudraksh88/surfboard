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
  const visibilityChanged = $derived(JSON.stringify(visibility) !== JSON.stringify(baselineVisibility));
  const dockChanged = $derived(
    behavior.launch_animation !== baseline.launch_animation || dockMode !== baselineDockMode,
  );
  const windowsChanged = $derived(behavior.current_desktop_only !== baseline.current_desktop_only);
  const TIMING_FIELDS = ['hover_delay_ms', 'thumbnail_dwell_ms', 'thumbnail_grace_ms'];
  const timingChanged = $derived(TIMING_FIELDS.some((f) => behavior[f] !== baseline[f]));
  function restoreDockGroup() {
    if (behavior.launch_animation !== baseline.launch_animation) {
      channel.commitPatch({ launch_animation: baseline.launch_animation });
    }
    if (dockMode !== baselineDockMode) ondockmode(baselineDockMode);
  }
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Visibility</h2></div>
      <button class="ghost-button" disabled={!visibilityChanged} onclick={() => channel.commitPatch({ visibility: { ...baselineVisibility } })} use:tip={visibilityChanged ? 'Restore visibility baseline' : 'Visibility matches the preset baseline'} aria-label="Restore visibility baseline">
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
        changed={visibility.mode !== baselineVisibility.mode} baseline={baselineVisibility.mode}
      />
      {#if hides}
        <ToggleRow label="Match dock width" hint="Reveal target follows the dock's current width" checked={visibility.edge_span_dynamic} changed={visibility.edge_span_dynamic !== baselineVisibility.edge_span_dynamic} baseline={baselineVisibility.edge_span_dynamic} onchange={(v) => visibilityCommit('edge_span_dynamic', v)} />
        {#if !visibility.edge_span_dynamic}
          <SliderRow label="Edge span" hint="Width of the centered reveal target" value={visibility.edge_span_px} min={64} max={3840} step={16} unit="px" changed={visibility.edge_span_px !== baselineVisibility.edge_span_px} baseline={baselineVisibility.edge_span_px} onpreview={(v) => visibilityPreview('edge_span_px', v)} oncommit={(v) => visibilityCommit('edge_span_px', v)} />
        {/if}
        <SliderRow label="Edge sensitivity" hint="Reveal target depth above the screen edge" value={visibility.edge_sensitivity_px} min={1} max={64} step={1} unit="px" changed={visibility.edge_sensitivity_px !== baselineVisibility.edge_sensitivity_px} baseline={baselineVisibility.edge_sensitivity_px} onpreview={(v) => visibilityPreview('edge_sensitivity_px', v)} oncommit={(v) => visibilityCommit('edge_sensitivity_px', v)} />
        <SliderRow label="Reveal delay" hint="Time held at the edge before showing" value={visibility.reveal_delay_ms} min={0} max={2000} step={25} unit="ms" changed={visibility.reveal_delay_ms !== baselineVisibility.reveal_delay_ms} baseline={baselineVisibility.reveal_delay_ms} onpreview={(v) => visibilityPreview('reveal_delay_ms', v)} oncommit={(v) => visibilityCommit('reveal_delay_ms', v)} />
        <SliderRow label="Hide delay" hint="Grace period after leaving the dock" value={visibility.hide_delay_ms} min={0} max={5000} step={25} unit="ms" changed={visibility.hide_delay_ms !== baselineVisibility.hide_delay_ms} baseline={baselineVisibility.hide_delay_ms} onpreview={(v) => visibilityPreview('hide_delay_ms', v)} oncommit={(v) => visibilityCommit('hide_delay_ms', v)} />
        {#if visibility.mode === 'dodge_windows'}
          <SliderRow label="Dodge clearance" hint="Extra gap kept clear around the dock" value={visibility.dodge_gap_px} min={0} max={64} step={1} unit="px" changed={visibility.dodge_gap_px !== baselineVisibility.dodge_gap_px} baseline={baselineVisibility.dodge_gap_px} onpreview={(v) => visibilityPreview('dodge_gap_px', v)} oncommit={(v) => visibilityCommit('dodge_gap_px', v)} />
        {/if}
        <SliderRow label="Slide duration" hint="Time taken to reveal or hide" value={visibility.animation_ms} min={0} max={1000} step={10} unit="ms" changed={visibility.animation_ms !== baselineVisibility.animation_ms} baseline={baselineVisibility.animation_ms} onpreview={(v) => visibilityPreview('animation_ms', v)} oncommit={(v) => visibilityCommit('animation_ms', v)} />
        <ToggleRow label="Show while tuning" hint="Keep the dock revealed while this window is open" checked={visibility.settings_reveal} changed={visibility.settings_reveal !== baselineVisibility.settings_reveal} baseline={baselineVisibility.settings_reveal} onchange={(v) => visibilityCommit('settings_reveal', v)} />
      {/if}
    </section>
    <p class="group-footnote">Always visible reserves workspace. The other modes let windows use the full screen.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Dock</h2></div>
      <button class="ghost-button" disabled={!dockChanged} onclick={restoreDockGroup} use:tip={dockChanged ? 'Restore dock baseline' : 'Dock matches the preset baseline'} aria-label="Restore dock baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Dock style and launch feedback">
      <PopupRow
        label="Dock style"
        hint="Relationship to the bottom edge"
        value={dockMode}
        options={[
          { value: 'floating', label: 'Floating' },
          { value: 'docked', label: 'Docked' },
        ]}
        onchange={ondockmode}
        changed={dockMode !== baselineDockMode} baseline={baselineDockMode}
      />
      <PopupRow
        label="Launch animation"
        hint="Feedback while an application starts"
        value={behavior.launch_animation}
        options={[
          { value: 'a', label: 'Double hop' },
          { value: 'c', label: 'Elastic' },
          { value: 'm', label: 'macOS' },
        ]}
        onchange={(mode) => channel.commit('launch_animation', mode)}
        changed={behavior.launch_animation !== baseline.launch_animation} baseline={baseline.launch_animation}
      />
    </section>
    <p class="group-footnote">Floating keeps a detached plate above the screen edge; Docked sits flush against it.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Windows</h2></div>
      <button class="ghost-button" disabled={!windowsChanged} onclick={() => channel.commitPatch({ current_desktop_only: baseline.current_desktop_only })} use:tip={windowsChanged ? 'Restore windows baseline' : 'Windows matches the preset baseline'} aria-label="Restore windows baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Window filtering">
      <ToggleRow label="Current desktop only" hint="Show only windows on the active virtual desktop" checked={behavior.current_desktop_only} changed={windowsChanged} baseline={baseline.current_desktop_only} onchange={(v) => channel.commit('current_desktop_only', v)} />
    </section>
    <p class="group-footnote">Pinned apps keep their place. Windows on other desktops leave the dock until you switch back.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Timing</h2></div>
      <button class="ghost-button" disabled={!timingChanged} onclick={() => channel.commitPatch(Object.fromEntries(TIMING_FIELDS.map((f) => [f, baseline[f]])))} use:tip={timingChanged ? 'Restore timing baseline' : 'Timing matches the preset baseline'} aria-label="Restore timing baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Hover and popup timing">
      <SliderRow label="Hover intent" hint="Delay before magnification begins" value={behavior.hover_delay_ms} min={0} max={500} step={10} unit="ms" changed={behavior.hover_delay_ms !== baseline.hover_delay_ms} baseline={baseline.hover_delay_ms} onpreview={(v) => channel.preview('hover_delay_ms', v)} oncommit={(v) => channel.commit('hover_delay_ms', v)} />
      <SliderRow label="Preview dwell" hint="Wait before window previews open" value={behavior.thumbnail_dwell_ms} min={0} max={1500} step={25} unit="ms" changed={behavior.thumbnail_dwell_ms !== baseline.thumbnail_dwell_ms} baseline={baseline.thumbnail_dwell_ms} onpreview={(v) => channel.preview('thumbnail_dwell_ms', v)} oncommit={(v) => channel.commit('thumbnail_dwell_ms', v)} />
      <SliderRow label="Popup grace" hint="Time allowed to reach the preview" value={behavior.thumbnail_grace_ms} min={0} max={1000} step={25} unit="ms" changed={behavior.thumbnail_grace_ms !== baseline.thumbnail_grace_ms} baseline={baseline.thumbnail_grace_ms} onpreview={(v) => channel.preview('thumbnail_grace_ms', v)} oncommit={(v) => channel.commit('thumbnail_grace_ms', v)} />
    </section>
    <p class="group-footnote">Timing changes apply immediately, without restarting the dock.</p>
  </div>
</div>
