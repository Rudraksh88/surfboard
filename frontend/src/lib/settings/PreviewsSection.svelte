<script>
  import SurfaceControl from '../SurfaceControl.svelte';

  let { windowPreviews, previewSingleWindow, onsetsingle, onnavigate, channel } = $props();

  const popupWidth = $derived(
    2 * windowPreviews.thumbnail_width + windowPreviews.tile_gap + 2 * windowPreviews.panel_padding,
  );
  const popupHeight = $derived(
    windowPreviews.thumbnail_height + 28 + 2 * windowPreviews.panel_padding,
  );
  const popupScale = $derived(Math.min(1, 360 / popupWidth, 170 / popupHeight));
</script>

<div class="studio-layout preview-studio">
  <section class="surface-stage preview-stage" aria-label="Live window preview geometry">
    <div class="stage-heading">
      <div>
        <span class="kicker preview-kicker">LIVE POPUP GEOMETRY</span>
        <h2>Windows, at a glance.</h2>
      </div>
      <span class="renderer-pill preview-pill"><i></i> PIPEWIRE</span>
    </div>

    <div class="preview-field window-preview-field" aria-hidden="true">
      <span class="aura aura-one"></span>
      <span class="aura aura-two"></span>
      <div class="preview-anchor"><span></span><i></i><span></span></div>
      <div
        class="thumbnail-popup-demo"
        style={`--popup-width: ${popupWidth}px; --popup-height: ${popupHeight}px; --thumb-width: ${windowPreviews.thumbnail_width}px; --thumb-height: ${windowPreviews.thumbnail_height}px; --thumb-gap: ${windowPreviews.tile_gap}px; --popup-pad: ${windowPreviews.panel_padding}px; --popup-scale: ${popupScale}`}
      >
        <div class="preview-card blue-card"><span class="preview-scene"><i></i><i></i><i></i></span><strong>Workspace</strong></div>
        <div class="preview-card coral-card"><span class="preview-scene"><i></i><i></i><i></i></span><strong>Reference</strong></div>
      </div>
      <span class="preview-measure popup-width-measure">{Math.round(popupWidth)} px popup</span>
      <span class="preview-measure popup-height-measure">{Math.round(popupHeight)} px</span>
    </div>

    <div class="contract-state">
      <div class="contract-icon preview-contract-icon">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v12H4V5Zm2 2v8h12V7H6Zm2 12h8v2H8v-2Z"></path></svg>
      </div>
      <div>
        <strong>Live renderer geometry</strong>
        <small>Open thumbnail surfaces resize in place; new popups inherit the same canonical values.</small>
      </div>
      <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
    </div>
  </section>

  <aside class="surface-inspector preview-inspector" aria-label="Window preview controls">
    <div class="inspector-heading">
      <div><h3>Preview controls</h3><p>Preview instantly · save automatically</p></div>
      <button class="reset-button" onclick={() => channel.reset()} title="Reset window preview defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </div>

    <div class="controls-scroll preview-controls">
      <button
        class:on={previewSingleWindow}
        class="preview-toggle"
        onclick={() => onsetsingle(!previewSingleWindow)}
        role="switch"
        aria-checked={previewSingleWindow}
      >
        <span class="switch-copy"><strong>Single-window previews</strong><small>Show a popup even when an app has one window</small></span>
        <span class="switch-track" aria-hidden="true"><i></i></span>
      </button>

      <div class="control-summary preview-summary">
        <span class="surface-symbol preview-symbol"><i></i></span>
        <div><strong>Popup geometry</strong><small>PipeWire tiles · live surface allocation</small></div>
        <span>LIVE</span>
      </div>
      <SurfaceControl label="Thumbnail width" hint="Width of each captured window" value={windowPreviews.thumbnail_width} min={180} max={420} step={1} unit="px" onpreview={(v) => channel.preview('thumbnail_width', v)} oncommit={(v) => channel.commit('thumbnail_width', v)} />
      <SurfaceControl label="Thumbnail height" hint="Height of each captured window" value={windowPreviews.thumbnail_height} min={100} max={280} step={1} unit="px" onpreview={(v) => channel.preview('thumbnail_height', v)} oncommit={(v) => channel.commit('thumbnail_height', v)} />
      <SurfaceControl label="Tile gap" hint="Space between window previews" value={windowPreviews.tile_gap} min={0} max={40} step={1} unit="px" onpreview={(v) => channel.preview('tile_gap', v)} oncommit={(v) => channel.commit('tile_gap', v)} />
      <SurfaceControl label="Panel padding" hint="Clearance around the popup content" value={windowPreviews.panel_padding} min={4} max={32} step={1} unit="px" onpreview={(v) => channel.preview('panel_padding', v)} oncommit={(v) => channel.commit('panel_padding', v)} />

      <button class="timing-link" onclick={() => onnavigate('behavior')}>
        <span><strong>Popup timing</strong><small>Dwell and grace live under Behavior</small></span>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3 5 5-5 5"></path></svg>
      </button>
    </div>
  </aside>
</div>
