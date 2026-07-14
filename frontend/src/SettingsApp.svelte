<script>
  import SurfaceControl from './lib/SurfaceControl.svelte';

  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  let selectedSurface = $state('plate');
  let previewFrame = 0;
  let queuedPreview = null;
  const surface = $derived(snapshot?.config?.surfaces);
  const revision = $derived(snapshot?.revision ?? 0);
  const shellRadius = $derived(snapshot?.settings_surface?.radius ?? 20);

  window.__settings = {
    applySnapshot: (next) => {
      snapshot = next && typeof next === 'object' ? next : null;
    },
  };

  $effect(() => send({ type: 'ready' }));

  const sections = [
    { id: 'appearance', label: 'Appearance', icon: 'M12 3a9 9 0 1 0 0 18V3Zm0 2.2v13.6a6.8 6.8 0 0 1 0-13.6Z' },
    { id: 'layout', label: 'Layout', icon: 'M4 4h6v7H4V4Zm10 0h6v4h-6V4Zm0 8h6v8h-6v-8ZM4 15h6v5H4v-5Z' },
    { id: 'behavior', label: 'Behavior', icon: 'M5 7h8v2H5V7Zm12 0h2v2h-2V7ZM5 15h2v2H5v-2Zm6 0h8v2h-8v-2ZM13 5h4v6h-4V5ZM7 13h4v6H7v-6Z' },
    { id: 'previews', label: 'Window previews', icon: 'M4 5h16v12H4V5Zm2 2v8h12V7H6Zm3 12h6v2H9v-2Z' },
    { id: 'files', label: 'Files and menus', icon: 'M3 6h7l2 2h9v11H3V6Zm2 4v7h14v-7H5Z' },
    { id: 'advanced', label: 'Advanced', icon: 'M12 2l1.2 4.1L17 8l-3.8 1.9L12 14l-1.2-4.1L7 8l3.8-1.9L12 2Zm6 10 .8 2.7L21 16l-2.2 1.3L18 20l-.8-2.7L15 16l2.2-1.3L18 12ZM5 13l.9 3.1L9 18l-3.1 1.9L5 23l-.9-3.1L1 18l3.1-1.9L5 13Z' },
  ];

  function mergePatch(base, group, field, value) {
    return {
      ...(base || {}),
      [group]: { ...(base?.[group] || {}), [field]: value },
    };
  }

  function previewField(group, field, value) {
    queuedPreview = mergePatch(queuedPreview, group, field, value);
    if (previewFrame) return;
    previewFrame = requestAnimationFrame(() => {
      previewFrame = 0;
      const patch = queuedPreview;
      queuedPreview = null;
      if (patch) send({ type: 'surfacepreview', patch });
    });
  }

  function commitField(group, field, value) {
    if (previewFrame) cancelAnimationFrame(previewFrame);
    previewFrame = 0;
    const patch = mergePatch(queuedPreview, group, field, value);
    queuedPreview = null;
    send({ type: 'surfacecommit', patch });
  }

  function resetSurface() {
    if (previewFrame) cancelAnimationFrame(previewFrame);
    previewFrame = 0;
    queuedPreview = null;
    send({ type: 'resetsurface', target: selectedSurface });
  }

  function close() {
    send({ type: 'close' });
  }

  function keydown(event) {
    if (event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={keydown} />

<main
  class="settings-shell"
  style={`--settings-surface-radius: ${shellRadius}px`}
  aria-label="svelte-dock Settings"
>
  <aside class="sidebar">
    <div class="window-chrome" aria-hidden="true">
      <span class="window-dot close-dot"></span>
      <span class="window-dot minimize-dot"></span>
      <span class="window-dot neutral-dot"></span>
    </div>

    <div class="brand">
      <span class="brand-glyph" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
      <span class="brand-name">svelte<span>dock</span></span>
    </div>

    <nav aria-label="Settings sections">
      {#each sections as section, index}
        <button
          class:active={index === 0}
          disabled={index !== 0}
          title={index === 0 ? '' : 'Coming in the next slices'}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={section.icon}></path></svg>
          <span>{section.label}</span>
          {#if index === 0}<i aria-hidden="true"></i>{/if}
        </button>
      {/each}
    </nav>

    <div class="sidebar-footer">
      <div class="sync-beacon" class:connected={snapshot !== null}><i></i><span></span></div>
      <div>
        <strong>{snapshot ? 'Dock connected' : 'Connecting'}</strong>
        <small>{snapshot ? `Live revision ${revision}` : 'Waiting for host'}</small>
      </div>
    </div>
  </aside>

  <section class="content">
    <header class="topbar">
      <div class="title-block">
        <p>Dock preferences <span>/</span> Appearance</p>
        <h1>Surface studio</h1>
      </div>
      <div class="top-actions">
        <span class="status-chip"><i></i> Live preview</span>
        <button class="close" onclick={close} aria-label="Close Settings" title="Close (Esc)">
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m5.5 5.5 9 9m0-9-9 9"></path></svg>
        </button>
      </div>
    </header>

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
          style={`--plate-radius: ${surface?.plate?.radius ?? 28}px; --tooltip-radius: ${surface?.tooltip?.radius ?? 5}px; --tooltip-arrow-height: ${surface?.tooltip?.arrow_height ?? 8}px`}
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
          <button class="reset-button" onclick={resetSurface} title={`Reset ${selectedSurface} defaults`}>
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="surface-tabs" role="tablist" aria-label="Surface type">
          <button class:active={selectedSurface === 'plate'} onclick={() => (selectedSurface = 'plate')} role="tab" aria-selected={selectedSurface === 'plate'}>
            <span class="tab-shape plate-tab"></span> Dock plate
          </button>
          <button class:active={selectedSurface === 'tooltip'} onclick={() => (selectedSurface = 'tooltip')} role="tab" aria-selected={selectedSurface === 'tooltip'}>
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
            <SurfaceControl label="Client radius" hint="Cairo corner extent" value={surface?.plate?.radius ?? 28} min={1} max={64} step={0.5} unit="px" onpreview={(v) => previewField('plate', 'radius', v)} oncommit={(v) => commitField('plate', 'radius', v)} />
            <SurfaceControl label="Blur radius" hint="Compositor edge compensation" value={surface?.plate?.blur_radius ?? 32} min={1} max={64} step={0.5} unit="px" onpreview={(v) => previewField('plate', 'blur_radius', v)} oncommit={(v) => commitField('plate', 'blur_radius', v)} />
            <SurfaceControl label="Squircle character" hint="Cubic corner handle K" value={surface?.plate?.k ?? 0.8} min={0.5523} max={0.95} step={0.005} onpreview={(v) => previewField('plate', 'k', v)} oncommit={(v) => commitField('plate', 'k', v)} />
          {:else}
            <div class="control-summary tooltip-summary">
              <span class="surface-symbol tooltip-symbol"><i></i></span>
              <div><strong>Tooltip</strong><small>Pointed cubic + derivative AA</small></div>
              <span>LIVE</span>
            </div>
            <SurfaceControl accent="pink" label="Body radius" hint="Rounded label body" value={surface?.tooltip?.radius ?? 5} min={0.5} max={32} step={0.5} unit="px" onpreview={(v) => previewField('tooltip', 'radius', v)} oncommit={(v) => commitField('tooltip', 'radius', v)} />
            <SurfaceControl accent="pink" label="Arrow height" hint="Tip projection below body" value={surface?.tooltip?.arrow_height ?? 8} min={1} max={32} step={0.5} unit="px" onpreview={(v) => previewField('tooltip', 'arrow_height', v)} oncommit={(v) => commitField('tooltip', 'arrow_height', v)} />
            <SurfaceControl accent="pink" label="Arrow half-width" hint="Half of the arrow base" value={surface?.tooltip?.arrow_half ?? 6.3} min={0.5} max={32} step={0.1} unit="px" onpreview={(v) => previewField('tooltip', 'arrow_half', v)} oncommit={(v) => commitField('tooltip', 'arrow_half', v)} />
            <SurfaceControl accent="pink" label="Shoulder rounding" hint="Body-to-arrow transition" value={surface?.tooltip?.shoulder ?? 4} min={0} max={25.6} step={0.1} unit="px" onpreview={(v) => previewField('tooltip', 'shoulder', v)} oncommit={(v) => commitField('tooltip', 'shoulder', v)} />
            <SurfaceControl accent="pink" label="Tip rounding" hint="Cubic arrow tip radius" value={surface?.tooltip?.tip_radius ?? 1.6} min={0} max={9.6} step={0.1} unit="px" onpreview={(v) => previewField('tooltip', 'tip_radius', v)} oncommit={(v) => commitField('tooltip', 'tip_radius', v)} />
            <SurfaceControl accent="pink" label="Blur inset" hint="Mask alignment compensation" value={surface?.tooltip?.inset ?? 1} min={0} max={8} step={0.1} unit="px" onpreview={(v) => previewField('tooltip', 'inset', v)} oncommit={(v) => commitField('tooltip', 'inset', v)} />
            <SurfaceControl accent="pink" label="AA feather" hint="Derivative edge coverage" value={surface?.tooltip?.feather ?? 1} min={0.25} max={4} step={0.05} onpreview={(v) => previewField('tooltip', 'feather', v)} oncommit={(v) => commitField('tooltip', 'feather', v)} />
          {/if}
        </div>
      </aside>
    </div>
  </section>
</main>
