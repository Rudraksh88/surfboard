<script>
  import SurfaceControl from '../SurfaceControl.svelte';
  import { dockGeometry } from '../dock-geometry.js';

  let { layout, surface, channel } = $props();

  // Demo composition: four icons and one separator on the shared geometry
  // contract (dock-geometry.js is what the dock itself derives from).
  const geometry = $derived(
    dockGeometry({
      iconSize: layout.icon_size,
      maxZoom: layout.max_zoom,
      tileGap: layout.tile_gap,
      padX: layout.side_padding,
      padTop: layout.top_padding,
      padBottom: layout.bottom_padding,
      indicatorBottomOffset: layout.indicator_offset,
      marginBottom: layout.floating_margin,
      reservedTopClearance: layout.reserved_top_clearance,
    }),
  );
  const previewWidth = $derived(
    4 * geometry.base + geometry.separatorWidth + 4 * geometry.tileGap + 2 * geometry.padX,
  );
  const previewHeight = $derived(geometry.plateHeight);
  const previewScale = $derived(Math.min(1, 300 / previewWidth, 112 / previewHeight));
</script>

<div class="studio-layout layout-studio">
  <section class="surface-stage layout-stage" aria-label="Live dock layout preview">
    <div class="stage-heading">
      <div>
        <span class="kicker">LIVE GEOMETRY PREVIEW</span>
        <h2>Every edge stays connected.</h2>
      </div>
      <span class="renderer-pill layout-pill"><i></i> CONTRACT</span>
    </div>

    <div class="preview-field layout-preview-field" aria-hidden="true">
      <span class="aura aura-one"></span>
      <span class="aura aura-two"></span>
      <div
        class="workarea-guide"
        style={`--clearance: ${Math.max(0, geometry.reservedTopClearance * previewScale)}px; --dock-top: ${24 + geometry.marginBottom + previewHeight * previewScale}px`}
      >
        <span>reserved work area</span>
      </div>
      <div
        class="layout-dock-demo"
        style={`--layout-width: ${previewWidth}px; --layout-height: ${previewHeight}px; --layout-scale: ${previewScale}; --layout-icon: ${geometry.base}px; --layout-gap: ${geometry.tileGap}px; --layout-pad-x: ${geometry.padX}px; --layout-pad-top: ${geometry.padTop}px; --layout-pad-bottom: ${geometry.padBottom}px; --layout-float: ${geometry.marginBottom}px; --layout-indicator: ${geometry.indicatorBottomOffset}px; --layout-zoom: ${geometry.maxZoom}; --plate-radius: ${surface.plate.radius}px`}
      >
        <span class="demo-app blue"><i></i></span>
        <span class="demo-app violet zoom-sample"></span>
        <span class="demo-app coral"></span>
        <span class="demo-divider"></span>
        <span class="demo-app smoke"></span>
      </div>
      <span class="layout-measure width-measure">{Math.round(previewWidth)} px resting width</span>
      <span class="layout-measure height-measure">{Math.round(previewHeight)} px plate</span>
    </div>

    <div class="contract-state">
      <div class="contract-icon layout-contract-icon">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v14H4V5Zm2 2v10h12V7H6Zm-4 4h2v2H2v-2Zm18 0h2v2h-2v-2Z"></path></svg>
      </div>
      <div>
        <strong>One reactive layout contract</strong>
        <small>Plate, hit region, strut, tooltips, thumbnails, and minimize targets derive together.</small>
      </div>
      <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
    </div>
  </section>

  <aside class="surface-inspector layout-inspector" aria-label="Dock layout controls">
    <div class="inspector-heading">
      <div><h3>Layout controls</h3><p>Preview instantly · save automatically</p></div>
      <button class="reset-button" onclick={() => channel.reset()} title="Reset layout defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </div>

    <div class="controls-scroll layout-controls">
      <div class="control-summary layout-summary">
        <span class="surface-symbol layout-symbol"><i></i></span>
        <div><strong>Dock geometry</strong><small>Semantic inputs · derived consumers</small></div>
        <span>LIVE</span>
      </div>
      <SurfaceControl label="Resting icon size" hint="Base tile and minimize target" value={layout.icon_size} min={24} max={96} step={1} unit="px" onpreview={(v) => channel.preview('icon_size', v)} oncommit={(v) => channel.commit('icon_size', v)} />
      <SurfaceControl label="Maximum zoom" hint="Peak hover magnification" value={layout.max_zoom} min={1} max={2.5} step={0.05} unit="×" onpreview={(v) => channel.preview('max_zoom', v)} oncommit={(v) => channel.commit('max_zoom', v)} />
      <SurfaceControl label="Tile gap" hint="Space between resting slots" value={layout.tile_gap} min={0} max={48} step={1} unit="px" onpreview={(v) => channel.preview('tile_gap', v)} oncommit={(v) => channel.commit('tile_gap', v)} />
      <SurfaceControl label="Side padding" hint="Plate clearance beside the row" value={layout.side_padding} min={0} max={64} step={1} unit="px" onpreview={(v) => channel.preview('side_padding', v)} oncommit={(v) => channel.commit('side_padding', v)} />
      <SurfaceControl label="Top padding" hint="Clearance above resting icons" value={layout.top_padding} min={0} max={64} step={1} unit="px" onpreview={(v) => channel.preview('top_padding', v)} oncommit={(v) => channel.commit('top_padding', v)} />
      <SurfaceControl label="Bottom padding" hint="Indicator and lower clearance" value={layout.bottom_padding} min={4} max={64} step={1} unit="px" onpreview={(v) => channel.preview('bottom_padding', v)} oncommit={(v) => channel.commit('bottom_padding', v)} />
      <SurfaceControl label="Indicator offset" hint="Distance from the plate edge" value={layout.indicator_offset} min={0} max={Math.max(0, layout.bottom_padding - 4)} step={1} unit="px" onpreview={(v) => channel.preview('indicator_offset', v)} oncommit={(v) => channel.commit('indicator_offset', v)} />
      <SurfaceControl label="Floating margin" hint="Gap between plate and screen edge" value={layout.floating_margin} min={0} max={48} step={1} unit="px" onpreview={(v) => channel.preview('floating_margin', v)} oncommit={(v) => channel.commit('floating_margin', v)} />
      <SurfaceControl label="Top clearance" hint="Extra work-area reservation" value={layout.reserved_top_clearance} min={0} max={48} step={1} unit="px" onpreview={(v) => channel.preview('reserved_top_clearance', v)} oncommit={(v) => channel.commit('reserved_top_clearance', v)} />
    </div>
  </aside>
</div>
