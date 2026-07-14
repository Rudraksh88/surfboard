<script>
  import SurfaceControl from '../SurfaceControl.svelte';

  let { behavior, layout, surface, dockMode, ondockmode, channel } = $props();
</script>

<div class="studio-layout behavior-studio">
  <section class="surface-stage behavior-stage" aria-label="Live dock behavior preview">
    <div class="stage-heading">
      <div>
        <span class="kicker behavior-kicker">LIVE INTERACTION PREVIEW</span>
        <h2>Motion with intent.</h2>
      </div>
      <span class="renderer-pill behavior-pill"><i></i> REALTIME</span>
    </div>

    <div class="preview-field behavior-preview-field" aria-hidden="true">
      <span class="aura aura-one"></span>
      <span class="aura aura-two"></span>
      <div class="timing-readout dwell-readout"><strong>{behavior.thumbnail_dwell_ms}</strong><span>ms preview dwell</span></div>
      <div class="timing-readout hover-readout"><strong>{behavior.hover_delay_ms}</strong><span>ms hover intent</span></div>
      <div class:docked={dockMode === 'docked'} class="behavior-dock-demo" style={`--plate-radius: ${surface.plate.radius}px`}>
        <span class="demo-app blue"></span>
        <span class:motion-hop={behavior.launch_animation === 'a'} class:motion-squash={behavior.launch_animation === 'c'} class="demo-app violet motion-sample"><i></i></span>
        <span class="demo-app coral"></span>
      </div>
      <span class="edge-label">{dockMode === 'docked' ? 'Flush edge' : `${layout.floating_margin}px floating gap`}</span>
    </div>

    <div class="contract-state">
      <div class="contract-icon behavior-contract-icon">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3a9 9 0 1 0 9 9h-2a7 7 0 1 1-2.05-4.95L14 10h7V3l-2.62 2.62A8.96 8.96 0 0 0 12 3Z"></path></svg>
      </div>
      <div>
        <strong>Immediate, canonical behavior</strong>
        <small>Style, launch motion, hover intent, and popup timing update without a restart.</small>
      </div>
      <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
    </div>
  </section>

  <aside class="surface-inspector behavior-inspector" aria-label="Dock behavior controls">
    <div class="inspector-heading">
      <div><h3>Behavior controls</h3><p>Preview instantly · save automatically</p></div>
      <button class="reset-button" onclick={() => channel.reset()} title="Reset behavior defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </div>

    <div class="controls-scroll behavior-controls">
      <div class="choice-group">
        <div class="choice-heading"><strong>Dock style</strong><small>Relationship to the screen edge</small></div>
        <div class="choice-grid" role="radiogroup" aria-label="Dock style">
          <button class:active={dockMode === 'floating'} onclick={() => ondockmode('floating')} role="radio" aria-checked={dockMode === 'floating'}>
            <span class="choice-visual floating-visual"><i></i></span><strong>Floating</strong><small>Detached glass plate</small>
          </button>
          <button class:active={dockMode === 'docked'} onclick={() => ondockmode('docked')} role="radio" aria-checked={dockMode === 'docked'}>
            <span class="choice-visual docked-visual"><i></i></span><strong>Docked</strong><small>Flush screen edge</small>
          </button>
        </div>
      </div>

      <div class="choice-group animation-group">
        <div class="choice-heading"><strong>Launch animation</strong><small>Feedback while an application starts</small></div>
        <div class="choice-grid" role="radiogroup" aria-label="Launch animation">
          <button class:active={behavior.launch_animation === 'a'} onclick={() => channel.commit('launch_animation', 'a')} role="radio" aria-checked={behavior.launch_animation === 'a'}>
            <span class="choice-visual hop-visual"><i></i><i></i></span><strong>Double hop</strong><small>Light and familiar</small>
          </button>
          <button class:active={behavior.launch_animation === 'c'} onclick={() => channel.commit('launch_animation', 'c')} role="radio" aria-checked={behavior.launch_animation === 'c'}>
            <span class="choice-visual squash-visual"><i></i></span><strong>Elastic</strong><small>Squash and stretch</small>
          </button>
        </div>
      </div>

      <SurfaceControl label="Hover intent" hint="Delay before magnification begins" value={behavior.hover_delay_ms} min={0} max={500} step={10} unit="ms" onpreview={(v) => channel.preview('hover_delay_ms', v)} oncommit={(v) => channel.commit('hover_delay_ms', v)} />
      <SurfaceControl label="Preview dwell" hint="Wait before thumbnails open" value={behavior.thumbnail_dwell_ms} min={0} max={1500} step={25} unit="ms" onpreview={(v) => channel.preview('thumbnail_dwell_ms', v)} oncommit={(v) => channel.commit('thumbnail_dwell_ms', v)} />
      <SurfaceControl label="Popup grace" hint="Time allowed to reach the preview" value={behavior.thumbnail_grace_ms} min={0} max={1000} step={25} unit="ms" onpreview={(v) => channel.preview('thumbnail_grace_ms', v)} oncommit={(v) => channel.commit('thumbnail_grace_ms', v)} />
    </div>
  </aside>
</div>
