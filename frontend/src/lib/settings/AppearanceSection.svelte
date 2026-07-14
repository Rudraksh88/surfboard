<script>
  import SurfaceControl from '../SurfaceControl.svelte';

  let { surface, selectedSurface, onselectsurface, channel } = $props();

  const plate = $derived(surface.plate);
  const tooltip = $derived(surface.tooltip);
</script>

<div class="studio-layout">
  <section class="surface-stage" aria-label="Live surface preview">
    <div class="stage-heading">
      <div>
        <span class="kicker">LIVE COMPOSITOR PREVIEW</span>
        <h2>Glass, shaped precisely.</h2>
      </div>
      <span class="renderer-pill"><i></i> SDF</span>
    </div>

    <div
      class="preview-field"
      style={`--plate-radius: ${plate.radius}px; --tooltip-radius: ${tooltip.radius}px; --tooltip-arrow-height: ${tooltip.arrow_height}px`}
      aria-hidden="true"
    >
      <span class="aura aura-one"></span>
      <span class="aura aura-two"></span>
      <div class="tooltip-demo"><span>Appearance</span><i></i></div>
      <div class="dock-demo">
        <span class="demo-app blue"></span>
        <span class="demo-app violet"></span>
        <span class="demo-app coral"></span>
        <span class="demo-divider"></span>
        <span class="demo-app smoke"></span>
      </div>
    </div>

    <div class="contract-state">
      <div class="contract-icon">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12c0-4.4 3.6-8 8-8s8 3.6 8 8-3.6 8-8 8-8-3.6-8-8Zm3.2 0a4.8 4.8 0 1 0 9.6 0 4.8 4.8 0 0 0-9.6 0Z"></path></svg>
      </div>
      <div>
        <strong>One canonical surface contract</strong>
        <small>Cairo geometry and Better Blur are reading the same normalized state.</small>
      </div>
      <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
    </div>
  </section>

  <aside class="surface-inspector" aria-label="Current surface values">
    <div class="inspector-heading">
      <div><h3>Surface controls</h3><p>Preview instantly · save automatically</p></div>
      <button class="reset-button" onclick={() => channel.reset({ target: selectedSurface })} title={`Reset ${selectedSurface} defaults`}>
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </div>

    <div class="surface-tabs" role="tablist" aria-label="Surface type">
      <button class:active={selectedSurface === 'plate'} onclick={() => onselectsurface('plate')} role="tab" aria-selected={selectedSurface === 'plate'}>
        <span class="tab-shape plate-tab"></span> Dock plate
      </button>
      <button class:active={selectedSurface === 'tooltip'} onclick={() => onselectsurface('tooltip')} role="tab" aria-selected={selectedSurface === 'tooltip'}>
        <span class="tab-shape tooltip-tab"></span> Tooltip
      </button>
    </div>

    <div class="controls-scroll">
      {#if selectedSurface === 'plate'}
        <div class="control-summary plate-summary">
          <span class="surface-symbol"><i></i></span>
          <div><strong>Dock plate</strong><small>Cairo squircle + compositor SDF</small></div>
          <span>LIVE</span>
        </div>
        <SurfaceControl label="Client radius" hint="Cairo corner extent" value={plate.radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'radius', v)} oncommit={(v) => channel.commit('plate', 'radius', v)} />
        <SurfaceControl label="Blur radius" hint="Compositor edge compensation" value={plate.blur_radius} min={1} max={64} step={0.5} unit="px" onpreview={(v) => channel.preview('plate', 'blur_radius', v)} oncommit={(v) => channel.commit('plate', 'blur_radius', v)} />
        <SurfaceControl label="Squircle character" hint="Cubic corner handle K" value={plate.k} min={0.5523} max={0.95} step={0.005} onpreview={(v) => channel.preview('plate', 'k', v)} oncommit={(v) => channel.commit('plate', 'k', v)} />
      {:else}
        <div class="control-summary tooltip-summary">
          <span class="surface-symbol tooltip-symbol"><i></i></span>
          <div><strong>Tooltip</strong><small>Pointed cubic + derivative AA</small></div>
          <span>LIVE</span>
        </div>
        <SurfaceControl accent="pink" label="Body radius" hint="Rounded label body" value={tooltip.radius} min={0.5} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'radius', v)} oncommit={(v) => channel.commit('tooltip', 'radius', v)} />
        <SurfaceControl accent="pink" label="Arrow height" hint="Tip projection below body" value={tooltip.arrow_height} min={1} max={32} step={0.5} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_height', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_height', v)} />
        <SurfaceControl accent="pink" label="Arrow half-width" hint="Half of the arrow base" value={tooltip.arrow_half} min={0.5} max={32} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'arrow_half', v)} oncommit={(v) => channel.commit('tooltip', 'arrow_half', v)} />
        <SurfaceControl accent="pink" label="Shoulder rounding" hint="Body-to-arrow transition" value={tooltip.shoulder} min={0} max={25.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'shoulder', v)} oncommit={(v) => channel.commit('tooltip', 'shoulder', v)} />
        <SurfaceControl accent="pink" label="Tip rounding" hint="Cubic arrow tip radius" value={tooltip.tip_radius} min={0} max={9.6} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'tip_radius', v)} oncommit={(v) => channel.commit('tooltip', 'tip_radius', v)} />
        <SurfaceControl accent="pink" label="Blur inset" hint="Mask alignment compensation" value={tooltip.inset} min={0} max={8} step={0.1} unit="px" onpreview={(v) => channel.preview('tooltip', 'inset', v)} oncommit={(v) => channel.commit('tooltip', 'inset', v)} />
        <SurfaceControl accent="pink" label="AA feather" hint="Derivative edge coverage" value={tooltip.feather} min={0.25} max={4} step={0.05} onpreview={(v) => channel.preview('tooltip', 'feather', v)} oncommit={(v) => channel.commit('tooltip', 'feather', v)} />
      {/if}
    </div>
  </aside>
</div>
