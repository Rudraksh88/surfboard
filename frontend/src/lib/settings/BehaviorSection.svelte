<script>
  import SliderRow from './SliderRow.svelte';
  import PopupRow from './PopupRow.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

  let { behavior, baseline, dockMode, baselineDockMode, ondockmode, channel } = $props();
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Dock</h2></div>
      <button class="ghost-button" onclick={() => channel.reset()} use:tip={'Restore behavior baseline'} aria-label="Restore behavior baseline">
        <RotateCcw aria-hidden="true" />
      </button>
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
</div>
