<script>
  import SliderRow from './SliderRow.svelte';

  let { surface, channel } = $props();

  const plate = $derived(surface.plate);
  const tooltip = $derived(surface.tooltip);
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title">
        <h2>Dock plate</h2>
        <span
          class="shape-window plate-shape"
          style={`--r: ${Math.min(7, plate.radius * 0.25)}px`}
          aria-hidden="true"
        ><i></i></span>
      </div>
      <button class="ghost-button" onclick={() => channel.reset({ target: 'plate' })} title="Reset dock plate defaults" aria-label="Reset dock plate defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </header>
    <section class="group" aria-label="Dock plate surface">
      <SliderRow label="Corner radius" hint="Rounding of the plate" value={plate.radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'radius', v)} oncommit={(v) => channel.commit('plate', 'radius', v)} />
      <SliderRow label="Blur radius" hint="Compositor edge compensation" value={plate.blur_radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'blur_radius', v)} oncommit={(v) => channel.commit('plate', 'blur_radius', v)} />
      <SliderRow label="Squircle character" hint="Cubic corner handle K" value={plate.k} min={0.5523} max={0.95} step={0.005} onpreview={(v) => channel.preview('plate', 'k', v)} oncommit={(v) => channel.commit('plate', 'k', v)} />
    </section>
    <p class="group-footnote">The squircle glass behind the icon row. Changes preview on the real dock immediately and save automatically.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title">
        <h2>Tooltip</h2>
        <span
          class="shape-window tooltip-shape"
          style={`--r: ${Math.min(6, tooltip.radius * 0.8)}px; --arrow: ${Math.min(7, tooltip.arrow_height * 0.7)}px`}
          aria-hidden="true"
        ><i></i></span>
      </div>
      <button class="ghost-button" onclick={() => channel.reset({ target: 'tooltip' })} title="Reset tooltip defaults" aria-label="Reset tooltip defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </header>
    <section class="group" aria-label="Tooltip surface">
      <SliderRow label="Body radius" hint="Rounded label body" value={tooltip.radius} min={0.5} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'radius', v)} oncommit={(v) => channel.commit('tooltip', 'radius', v)} />
      <SliderRow label="Arrow height" hint="Tip projection below body" value={tooltip.arrow_height} min={1} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_height', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_height', v)} />
      <SliderRow label="Arrow half-width" hint="Half of the arrow base" value={tooltip.arrow_half} min={0.5} max={32} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_half', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_half', v)} />
      <SliderRow label="Shoulder rounding" hint="Body-to-arrow transition" value={tooltip.shoulder} min={0} max={25.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'shoulder', v)} oncommit={(v) => channel.commit('tooltip', 'shoulder', v)} />
      <SliderRow label="Tip rounding" hint="Cubic arrow tip radius" value={tooltip.tip_radius} min={0} max={9.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'tip_radius', v)} oncommit={(v) => channel.commit('tooltip', 'tip_radius', v)} />
      <SliderRow label="Blur inset" hint="Mask alignment compensation" value={tooltip.inset} min={0} max={8} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'inset', v)} oncommit={(v) => channel.commit('tooltip', 'inset', v)} />
      <SliderRow label="Edge feather" hint="Antialiased edge coverage" value={tooltip.feather} min={0.25} max={4} step={0.05} onpreview={(v) => channel.preview('tooltip', 'feather', v)} oncommit={(v) => channel.commit('tooltip', 'feather', v)} />
    </section>
    <p class="group-footnote">The pointed label shown above hovered dock icons.</p>
  </div>
</div>
