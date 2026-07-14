<script>
  import GlassSlider from './GlassSlider.svelte';

  let { surface, channel } = $props();

  const plate = $derived(surface.plate);
  const tooltip = $derived(surface.tooltip);
</script>

<div class="section-column">
  <section class="card" aria-label="Dock plate surface">
    <header class="card-head">
      <div class="card-title">
        <h2>Dock plate</h2>
        <p>Squircle glass behind the icon row</p>
      </div>
      <span
        class="shape-window plate-shape"
        style={`--r: ${Math.min(22, plate.radius * 0.6)}px`}
        aria-hidden="true"
      ><i></i></span>
      <button class="ghost-button" onclick={() => channel.reset({ target: 'plate' })} title="Reset dock plate defaults" aria-label="Reset dock plate defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </header>
    <div class="card-body">
      <GlassSlider label="Corner radius" hint="rounding of the plate" value={plate.radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'radius', v)} oncommit={(v) => channel.commit('plate', 'radius', v)} />
      <GlassSlider label="Blur radius" hint="compositor edge compensation" value={plate.blur_radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'blur_radius', v)} oncommit={(v) => channel.commit('plate', 'blur_radius', v)} />
      <GlassSlider label="Squircle character" hint="cubic corner handle K" value={plate.k} min={0.5523} max={0.95} step={0.005} onpreview={(v) => channel.preview('plate', 'k', v)} oncommit={(v) => channel.commit('plate', 'k', v)} />
    </div>
  </section>

  <section class="card" aria-label="Tooltip surface">
    <header class="card-head">
      <div class="card-title">
        <h2>Tooltip</h2>
        <p>Pointed label above hovered icons</p>
      </div>
      <span
        class="shape-window tooltip-shape"
        style={`--r: ${Math.min(12, tooltip.radius)}px; --arrow: ${Math.min(8, tooltip.arrow_height)}px`}
        aria-hidden="true"
      ><i></i></span>
      <button class="ghost-button" onclick={() => channel.reset({ target: 'tooltip' })} title="Reset tooltip defaults" aria-label="Reset tooltip defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </header>
    <div class="card-body">
      <GlassSlider label="Body radius" hint="rounded label body" value={tooltip.radius} min={0.5} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'radius', v)} oncommit={(v) => channel.commit('tooltip', 'radius', v)} />
      <GlassSlider label="Arrow height" hint="tip projection below body" value={tooltip.arrow_height} min={1} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_height', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_height', v)} />
      <GlassSlider label="Arrow half-width" hint="half of the arrow base" value={tooltip.arrow_half} min={0.5} max={32} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_half', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_half', v)} />
      <GlassSlider label="Shoulder rounding" hint="body-to-arrow transition" value={tooltip.shoulder} min={0} max={25.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'shoulder', v)} oncommit={(v) => channel.commit('tooltip', 'shoulder', v)} />
      <GlassSlider label="Tip rounding" hint="cubic arrow tip radius" value={tooltip.tip_radius} min={0} max={9.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'tip_radius', v)} oncommit={(v) => channel.commit('tooltip', 'tip_radius', v)} />
      <GlassSlider label="Blur inset" hint="mask alignment compensation" value={tooltip.inset} min={0} max={8} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'inset', v)} oncommit={(v) => channel.commit('tooltip', 'inset', v)} />
      <GlassSlider label="Edge feather" hint="antialiased edge coverage" value={tooltip.feather} min={0.25} max={4} step={0.05} onpreview={(v) => channel.preview('tooltip', 'feather', v)} oncommit={(v) => channel.commit('tooltip', 'feather', v)} />
    </div>
  </section>
</div>
