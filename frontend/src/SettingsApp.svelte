<script>
  import SurfaceControl from './lib/SurfaceControl.svelte';

  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  let selectedSection = $state('appearance');
  let selectedSurface = $state('plate');
  let surfacePreviewFrame = 0;
  let queuedSurfacePreview = null;
  let layoutPreviewFrame = 0;
  let queuedLayoutPreview = null;
  let behaviorPreviewFrame = 0;
  let queuedBehaviorPreview = null;
  let windowPreviewFrame = 0;
  let queuedWindowPreview = null;
  let filesMenuFrame = 0;
  let queuedFilesMenu = null;
  let applicationCatalog = $state([]);
  let appSearch = $state('');
  let customAppId = $state('');
  let runtimeStatus = $state(null);
  let copyState = $state('idle');
  let viewportWidth = $state(window.innerWidth);
  let viewportHeight = $state(window.innerHeight);
  const surface = $derived(snapshot?.config?.surfaces);
  const layout = $derived(snapshot?.config?.layout);
  const behavior = $derived(snapshot?.config?.behavior);
  const windowPreviews = $derived(snapshot?.config?.window_previews);
  const previewSingleWindow = $derived(snapshot?.config?.thumb_single_window ?? false);
  const recentFiles = $derived(snapshot?.config?.recent_files);
  const menus = $derived(snapshot?.config?.menus);
  const dockMode = $derived(snapshot?.config?.dock_mode ?? 'floating');
  const revision = $derived(snapshot?.revision ?? 0);
  const shellRadius = $derived(snapshot?.settings_surface?.radius ?? 20);
  const surfaceContract = $derived(snapshot?.surface_contract);
  const settingsContract = $derived({
    ...(surfaceContract?.settings ?? {}),
    width: viewportWidth,
    height: viewportHeight,
  });
  const compositorReady = $derived(
    runtimeStatus?.live_preview?.state === 'ready' &&
      runtimeStatus?.durable_sync?.state === 'ready',
  );
  const sectionMeta = $derived({
    appearance: { label: 'Appearance', title: 'Surface studio' },
    layout: { label: 'Layout', title: 'Layout studio' },
    behavior: { label: 'Behavior', title: 'Motion studio' },
    previews: { label: 'Window previews', title: 'Preview studio' },
    files: { label: 'Files and menus', title: 'Menu studio' },
    advanced: { label: 'Advanced', title: 'System studio' },
  }[selectedSection] ?? { label: 'Settings', title: 'Dock preferences' });
  const layoutPreviewWidth = $derived(
    4 * (layout?.icon_size ?? 50) +
      14 +
      4 * (layout?.tile_gap ?? 20) +
      2 * (layout?.side_padding ?? 16),
  );
  const layoutPreviewHeight = $derived(
    (layout?.icon_size ?? 50) +
      (layout?.top_padding ?? 16) +
      (layout?.bottom_padding ?? 16),
  );
  const layoutPreviewScale = $derived(
    Math.min(1, 300 / layoutPreviewWidth, 112 / layoutPreviewHeight),
  );
  const previewPopupWidth = $derived(
    2 * (windowPreviews?.thumbnail_width ?? 280) +
      (windowPreviews?.tile_gap ?? 16) +
      2 * (windowPreviews?.panel_padding ?? 12),
  );
  const previewPopupHeight = $derived(
    (windowPreviews?.thumbnail_height ?? 160) +
      28 +
      2 * (windowPreviews?.panel_padding ?? 12),
  );
  const previewPopupScale = $derived(
    Math.min(1, 360 / previewPopupWidth, 170 / previewPopupHeight),
  );
  const ruleApplications = $derived.by(() => {
    const applications = new Map(
      applicationCatalog.map((application) => [application.app_id, application]),
    );
    for (const appId of Object.keys(recentFiles?.app_overrides ?? {})) {
      if (!applications.has(appId)) {
        applications.set(appId, { app_id: appId, name: appId, icon: null });
      }
    }
    const query = appSearch.trim().toLowerCase();
    return [...applications.values()]
      .filter((application) => !query || application.name.toLowerCase().includes(query) || application.app_id.toLowerCase().includes(query))
      .sort((a, b) => a.name.localeCompare(b.name));
  });

  window.__settings = {
    applySnapshot: (next) => {
      snapshot = next && typeof next === 'object' ? next : null;
      runtimeStatus = next?.runtime ?? runtimeStatus;
    },
    applyCatalog: (applications) => {
      applicationCatalog = Array.isArray(applications) ? applications : [];
    },
    applyRuntimeStatus: (next) => {
      runtimeStatus = next && typeof next === 'object' ? next : runtimeStatus;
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
    queuedSurfacePreview = mergePatch(queuedSurfacePreview, group, field, value);
    if (surfacePreviewFrame) return;
    surfacePreviewFrame = requestAnimationFrame(() => {
      surfacePreviewFrame = 0;
      const patch = queuedSurfacePreview;
      queuedSurfacePreview = null;
      if (patch) send({ type: 'surfacepreview', patch });
    });
  }

  function commitField(group, field, value) {
    if (surfacePreviewFrame) cancelAnimationFrame(surfacePreviewFrame);
    surfacePreviewFrame = 0;
    const patch = mergePatch(queuedSurfacePreview, group, field, value);
    queuedSurfacePreview = null;
    send({ type: 'surfacecommit', patch });
  }

  function resetSurface() {
    if (surfacePreviewFrame) cancelAnimationFrame(surfacePreviewFrame);
    surfacePreviewFrame = 0;
    queuedSurfacePreview = null;
    send({ type: 'resetsurface', target: selectedSurface });
  }

  function previewLayoutField(field, value) {
    queuedLayoutPreview = { ...(queuedLayoutPreview || {}), [field]: value };
    if (layoutPreviewFrame) return;
    layoutPreviewFrame = requestAnimationFrame(() => {
      layoutPreviewFrame = 0;
      const patch = queuedLayoutPreview;
      queuedLayoutPreview = null;
      if (patch) send({ type: 'layoutpreview', patch });
    });
  }

  function commitLayoutField(field, value) {
    if (layoutPreviewFrame) cancelAnimationFrame(layoutPreviewFrame);
    layoutPreviewFrame = 0;
    const patch = { ...(queuedLayoutPreview || {}), [field]: value };
    queuedLayoutPreview = null;
    send({ type: 'layoutcommit', patch });
  }

  function resetLayout() {
    if (layoutPreviewFrame) cancelAnimationFrame(layoutPreviewFrame);
    layoutPreviewFrame = 0;
    queuedLayoutPreview = null;
    send({ type: 'resetlayout' });
  }

  function previewBehaviorField(field, value) {
    queuedBehaviorPreview = { ...(queuedBehaviorPreview || {}), [field]: value };
    if (behaviorPreviewFrame) return;
    behaviorPreviewFrame = requestAnimationFrame(() => {
      behaviorPreviewFrame = 0;
      const patch = queuedBehaviorPreview;
      queuedBehaviorPreview = null;
      if (patch) send({ type: 'behaviorpreview', patch });
    });
  }

  function commitBehaviorField(field, value) {
    if (behaviorPreviewFrame) cancelAnimationFrame(behaviorPreviewFrame);
    behaviorPreviewFrame = 0;
    const patch = { ...(queuedBehaviorPreview || {}), [field]: value };
    queuedBehaviorPreview = null;
    send({ type: 'behaviorcommit', patch });
  }

  function setDockMode(mode) {
    if (mode !== dockMode) send({ type: 'dockmode', mode });
  }

  function resetBehavior() {
    if (behaviorPreviewFrame) cancelAnimationFrame(behaviorPreviewFrame);
    behaviorPreviewFrame = 0;
    queuedBehaviorPreview = null;
    send({ type: 'resetbehavior' });
  }

  function previewWindowField(field, value) {
    queuedWindowPreview = { ...(queuedWindowPreview || {}), [field]: value };
    if (windowPreviewFrame) return;
    windowPreviewFrame = requestAnimationFrame(() => {
      windowPreviewFrame = 0;
      const patch = queuedWindowPreview;
      queuedWindowPreview = null;
      if (patch) send({ type: 'previewsettingspreview', patch });
    });
  }

  function commitWindowField(field, value) {
    if (windowPreviewFrame) cancelAnimationFrame(windowPreviewFrame);
    windowPreviewFrame = 0;
    const patch = { ...(queuedWindowPreview || {}), [field]: value };
    queuedWindowPreview = null;
    send({ type: 'previewsettingscommit', patch });
  }

  function setPreviewSingle(enabled) {
    if (enabled !== previewSingleWindow) send({ type: 'setpreviewsingle', enabled });
  }

  function resetWindowPreviews() {
    if (windowPreviewFrame) cancelAnimationFrame(windowPreviewFrame);
    windowPreviewFrame = 0;
    queuedWindowPreview = null;
    send({ type: 'resetpreviewsettings' });
  }

  function previewFilesMenuField(field, value) {
    queuedFilesMenu = { ...(queuedFilesMenu || {}), [field]: value };
    if (filesMenuFrame) return;
    filesMenuFrame = requestAnimationFrame(() => {
      filesMenuFrame = 0;
      const patch = queuedFilesMenu;
      queuedFilesMenu = null;
      if (patch) send({ type: 'filesmenupreview', patch });
    });
  }

  function commitFilesMenuField(field, value) {
    if (filesMenuFrame) cancelAnimationFrame(filesMenuFrame);
    filesMenuFrame = 0;
    const patch = { ...(queuedFilesMenu || {}), [field]: value };
    queuedFilesMenu = null;
    send({ type: 'filesmenucommit', patch });
  }

  function recentOverride(appId) {
    const overrides = recentFiles?.app_overrides ?? {};
    return Object.prototype.hasOwnProperty.call(overrides, appId) ? overrides[appId] : null;
  }

  function setRecentOverride(appId, enabled) {
    send({ type: 'recentoverride', app_id: appId, enabled });
  }

  function addCustomRule() {
    const appId = customAppId.trim();
    if (!appId) return;
    setRecentOverride(appId, true);
    customAppId = '';
    appSearch = '';
  }

  function resetFilesMenu() {
    if (filesMenuFrame) cancelAnimationFrame(filesMenuFrame);
    filesMenuFrame = 0;
    queuedFilesMenu = null;
    send({ type: 'resetfilesmenu' });
  }

  function resyncBetterBlur() {
    send({ type: 'resyncbetterblur' });
  }

  function reloadDock() {
    send({ type: 'reloaddock' });
  }

  function openInspector() {
    send({ type: 'inspector' });
  }

  function channelLabel(channel) {
    if (channel?.state === 'ready') return 'Verified';
    if (channel?.state === 'error') return 'Attention';
    return 'Checking';
  }

  function formatValue(value, digits = 2) {
    return Number.isFinite(value) ? Number(value).toFixed(digits).replace(/\.00$/, '') : '—';
  }

  function diagnosticsPayload() {
    return JSON.stringify({
      generated_at: new Date().toISOString(),
      revision,
      runtime: runtimeStatus,
      surface_contract: {
        ...surfaceContract,
        settings: settingsContract,
      },
      dock_mode: dockMode,
      layout,
      behavior,
      window_previews: windowPreviews,
      menus,
      recent_files: recentFiles,
    }, null, 2);
  }

  async function copyDiagnostics() {
    const text = diagnosticsPayload();
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const textarea = document.createElement('textarea');
        textarea.value = text;
        textarea.style.position = 'fixed';
        textarea.style.opacity = '0';
        document.body.appendChild(textarea);
        textarea.select();
        document.execCommand('copy');
        textarea.remove();
      }
      copyState = 'copied';
    } catch {
      copyState = 'failed';
    }
    setTimeout(() => (copyState = 'idle'), 1800);
  }

  function close() {
    send({ type: 'close' });
  }

  function minimize() {
    send({ type: 'minimize' });
  }

  function viewportChanged() {
    viewportWidth = window.innerWidth;
    viewportHeight = window.innerHeight;
  }

  function keydown(event) {
    if (event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={keydown} onresize={viewportChanged} />

<main
  class="settings-shell"
  style={`--settings-surface-radius: ${shellRadius}px`}
  aria-label="svelte-dock Settings"
>
  <div class="resize-handles" aria-hidden="true">
    <span class="resize-n"></span><span class="resize-e"></span>
    <span class="resize-s"></span><span class="resize-w"></span>
    <span class="resize-nw"></span><span class="resize-ne"></span>
    <span class="resize-se"></span><span class="resize-sw"></span>
  </div>
  <aside class="sidebar">
    <div class="window-chrome" aria-label="Window controls">
      <button class="window-dot close-dot" onclick={close} aria-label="Close Settings"></button>
      <button class="window-dot minimize-dot" onclick={minimize} aria-label="Minimize Settings"></button>
      <span class="window-dot neutral-dot" aria-hidden="true"></span>
    </div>

    <div class="brand">
      <span class="brand-glyph" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
      <span class="brand-name">svelte<span>dock</span></span>
    </div>

    <nav aria-label="Settings sections">
      {#each sections as section}
        <button
          class:active={section.id === selectedSection}
          title={section.label}
          onclick={() => (selectedSection = section.id)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={section.icon}></path></svg>
          <span>{section.label}</span>
          {#if section.id === selectedSection}<i aria-hidden="true"></i>{/if}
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
        <p>Dock preferences <span>/</span> {sectionMeta.label}</p>
        <h1>{sectionMeta.title}</h1>
      </div>
      <div class="top-actions">
        <span class="status-chip"><i></i> Live preview</span>
        <button class="close" onclick={close} aria-label="Close Settings" title="Close (Esc)">
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m5.5 5.5 9 9m0-9-9 9"></path></svg>
        </button>
      </div>
    </header>

    {#if selectedSection === 'appearance'}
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
    {:else if selectedSection === 'layout'}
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
            style={`--clearance: ${Math.max(0, (layout?.reserved_top_clearance ?? 0) * layoutPreviewScale)}px; --dock-top: ${24 + (layout?.floating_margin ?? 8) + layoutPreviewHeight * layoutPreviewScale}px`}
          >
            <span>reserved work area</span>
          </div>
          <div
            class="layout-dock-demo"
            style={`--layout-width: ${layoutPreviewWidth}px; --layout-height: ${layoutPreviewHeight}px; --layout-scale: ${layoutPreviewScale}; --layout-icon: ${layout?.icon_size ?? 50}px; --layout-gap: ${layout?.tile_gap ?? 20}px; --layout-pad-x: ${layout?.side_padding ?? 16}px; --layout-pad-top: ${layout?.top_padding ?? 16}px; --layout-pad-bottom: ${layout?.bottom_padding ?? 16}px; --layout-float: ${layout?.floating_margin ?? 8}px; --layout-indicator: ${layout?.indicator_offset ?? 6}px; --layout-zoom: ${layout?.max_zoom ?? 1.8}; --plate-radius: ${surface?.plate?.radius ?? 28}px`}
          >
            <span class="demo-app blue"><i></i></span>
            <span class="demo-app violet zoom-sample"></span>
            <span class="demo-app coral"></span>
            <span class="demo-divider"></span>
            <span class="demo-app smoke"></span>
          </div>
          <span class="layout-measure width-measure">{Math.round(layoutPreviewWidth)} px resting width</span>
          <span class="layout-measure height-measure">{Math.round(layoutPreviewHeight)} px plate</span>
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
          <button class="reset-button" onclick={resetLayout} title="Reset layout defaults">
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="controls-scroll layout-controls">
          <div class="control-summary layout-summary">
            <span class="surface-symbol layout-symbol"><i></i></span>
            <div><strong>Dock geometry</strong><small>Semantic inputs · derived consumers</small></div>
            <span>LIVE</span>
          </div>
          <SurfaceControl label="Resting icon size" hint="Base tile and minimize target" value={layout?.icon_size ?? 50} min={24} max={96} step={1} unit="px" onpreview={(v) => previewLayoutField('icon_size', v)} oncommit={(v) => commitLayoutField('icon_size', v)} />
          <SurfaceControl label="Maximum zoom" hint="Peak hover magnification" value={layout?.max_zoom ?? 1.8} min={1} max={2.5} step={0.05} unit="×" onpreview={(v) => previewLayoutField('max_zoom', v)} oncommit={(v) => commitLayoutField('max_zoom', v)} />
          <SurfaceControl label="Tile gap" hint="Space between resting slots" value={layout?.tile_gap ?? 20} min={0} max={48} step={1} unit="px" onpreview={(v) => previewLayoutField('tile_gap', v)} oncommit={(v) => commitLayoutField('tile_gap', v)} />
          <SurfaceControl label="Side padding" hint="Plate clearance beside the row" value={layout?.side_padding ?? 16} min={0} max={64} step={1} unit="px" onpreview={(v) => previewLayoutField('side_padding', v)} oncommit={(v) => commitLayoutField('side_padding', v)} />
          <SurfaceControl label="Top padding" hint="Clearance above resting icons" value={layout?.top_padding ?? 16} min={0} max={64} step={1} unit="px" onpreview={(v) => previewLayoutField('top_padding', v)} oncommit={(v) => commitLayoutField('top_padding', v)} />
          <SurfaceControl label="Bottom padding" hint="Indicator and lower clearance" value={layout?.bottom_padding ?? 16} min={4} max={64} step={1} unit="px" onpreview={(v) => previewLayoutField('bottom_padding', v)} oncommit={(v) => commitLayoutField('bottom_padding', v)} />
          <SurfaceControl label="Indicator offset" hint="Distance from the plate edge" value={layout?.indicator_offset ?? 6} min={0} max={Math.max(0, (layout?.bottom_padding ?? 16) - 4)} step={1} unit="px" onpreview={(v) => previewLayoutField('indicator_offset', v)} oncommit={(v) => commitLayoutField('indicator_offset', v)} />
          <SurfaceControl label="Floating margin" hint="Gap between plate and screen edge" value={layout?.floating_margin ?? 8} min={0} max={48} step={1} unit="px" onpreview={(v) => previewLayoutField('floating_margin', v)} oncommit={(v) => commitLayoutField('floating_margin', v)} />
          <SurfaceControl label="Top clearance" hint="Extra work-area reservation" value={layout?.reserved_top_clearance ?? 0} min={0} max={48} step={1} unit="px" onpreview={(v) => previewLayoutField('reserved_top_clearance', v)} oncommit={(v) => commitLayoutField('reserved_top_clearance', v)} />
        </div>
      </aside>
    </div>
    {:else if selectedSection === 'behavior'}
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
          <div class="timing-readout dwell-readout"><strong>{behavior?.thumbnail_dwell_ms ?? 350}</strong><span>ms preview dwell</span></div>
          <div class="timing-readout hover-readout"><strong>{behavior?.hover_delay_ms ?? 0}</strong><span>ms hover intent</span></div>
          <div class:docked={dockMode === 'docked'} class="behavior-dock-demo" style={`--plate-radius: ${surface?.plate?.radius ?? 28}px`}>
            <span class="demo-app blue"></span>
            <span class:motion-hop={(behavior?.launch_animation ?? 'a') === 'a'} class:motion-squash={(behavior?.launch_animation ?? 'a') === 'c'} class="demo-app violet motion-sample"><i></i></span>
            <span class="demo-app coral"></span>
          </div>
          <span class="edge-label">{dockMode === 'docked' ? 'Flush edge' : `${layout?.floating_margin ?? 8}px floating gap`}</span>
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
          <button class="reset-button" onclick={resetBehavior} title="Reset behavior defaults">
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="controls-scroll behavior-controls">
          <div class="choice-group">
            <div class="choice-heading"><strong>Dock style</strong><small>Relationship to the screen edge</small></div>
            <div class="choice-grid" role="radiogroup" aria-label="Dock style">
              <button class:active={dockMode === 'floating'} onclick={() => setDockMode('floating')} role="radio" aria-checked={dockMode === 'floating'}>
                <span class="choice-visual floating-visual"><i></i></span><strong>Floating</strong><small>Detached glass plate</small>
              </button>
              <button class:active={dockMode === 'docked'} onclick={() => setDockMode('docked')} role="radio" aria-checked={dockMode === 'docked'}>
                <span class="choice-visual docked-visual"><i></i></span><strong>Docked</strong><small>Flush screen edge</small>
              </button>
            </div>
          </div>

          <div class="choice-group animation-group">
            <div class="choice-heading"><strong>Launch animation</strong><small>Feedback while an application starts</small></div>
            <div class="choice-grid" role="radiogroup" aria-label="Launch animation">
              <button class:active={(behavior?.launch_animation ?? 'a') === 'a'} onclick={() => commitBehaviorField('launch_animation', 'a')} role="radio" aria-checked={(behavior?.launch_animation ?? 'a') === 'a'}>
                <span class="choice-visual hop-visual"><i></i><i></i></span><strong>Double hop</strong><small>Light and familiar</small>
              </button>
              <button class:active={(behavior?.launch_animation ?? 'a') === 'c'} onclick={() => commitBehaviorField('launch_animation', 'c')} role="radio" aria-checked={(behavior?.launch_animation ?? 'a') === 'c'}>
                <span class="choice-visual squash-visual"><i></i></span><strong>Elastic</strong><small>Squash and stretch</small>
              </button>
            </div>
          </div>

          <SurfaceControl label="Hover intent" hint="Delay before magnification begins" value={behavior?.hover_delay_ms ?? 0} min={0} max={500} step={10} unit="ms" onpreview={(v) => previewBehaviorField('hover_delay_ms', v)} oncommit={(v) => commitBehaviorField('hover_delay_ms', v)} />
          <SurfaceControl label="Preview dwell" hint="Wait before thumbnails open" value={behavior?.thumbnail_dwell_ms ?? 350} min={0} max={1500} step={25} unit="ms" onpreview={(v) => previewBehaviorField('thumbnail_dwell_ms', v)} oncommit={(v) => commitBehaviorField('thumbnail_dwell_ms', v)} />
          <SurfaceControl label="Popup grace" hint="Time allowed to reach the preview" value={behavior?.thumbnail_grace_ms ?? 250} min={0} max={1000} step={25} unit="ms" onpreview={(v) => previewBehaviorField('thumbnail_grace_ms', v)} oncommit={(v) => commitBehaviorField('thumbnail_grace_ms', v)} />
        </div>
      </aside>
    </div>
    {:else if selectedSection === 'previews'}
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
            style={`--popup-width: ${previewPopupWidth}px; --popup-height: ${previewPopupHeight}px; --thumb-width: ${windowPreviews?.thumbnail_width ?? 280}px; --thumb-height: ${windowPreviews?.thumbnail_height ?? 160}px; --thumb-gap: ${windowPreviews?.tile_gap ?? 16}px; --popup-pad: ${windowPreviews?.panel_padding ?? 12}px; --popup-scale: ${previewPopupScale}`}
          >
            <div class="preview-card blue-card"><span class="preview-scene"><i></i><i></i><i></i></span><strong>Workspace</strong></div>
            <div class="preview-card coral-card"><span class="preview-scene"><i></i><i></i><i></i></span><strong>Reference</strong></div>
          </div>
          <span class="preview-measure popup-width-measure">{Math.round(previewPopupWidth)} px popup</span>
          <span class="preview-measure popup-height-measure">{Math.round(previewPopupHeight)} px</span>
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
          <button class="reset-button" onclick={resetWindowPreviews} title="Reset window preview defaults">
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="controls-scroll preview-controls">
          <button
            class:on={previewSingleWindow}
            class="preview-toggle"
            onclick={() => setPreviewSingle(!previewSingleWindow)}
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
          <SurfaceControl label="Thumbnail width" hint="Width of each captured window" value={windowPreviews?.thumbnail_width ?? 280} min={180} max={420} step={1} unit="px" onpreview={(v) => previewWindowField('thumbnail_width', v)} oncommit={(v) => commitWindowField('thumbnail_width', v)} />
          <SurfaceControl label="Thumbnail height" hint="Height of each captured window" value={windowPreviews?.thumbnail_height ?? 160} min={100} max={280} step={1} unit="px" onpreview={(v) => previewWindowField('thumbnail_height', v)} oncommit={(v) => commitWindowField('thumbnail_height', v)} />
          <SurfaceControl label="Tile gap" hint="Space between window previews" value={windowPreviews?.tile_gap ?? 16} min={0} max={40} step={1} unit="px" onpreview={(v) => previewWindowField('tile_gap', v)} oncommit={(v) => commitWindowField('tile_gap', v)} />
          <SurfaceControl label="Panel padding" hint="Clearance around the popup content" value={windowPreviews?.panel_padding ?? 12} min={4} max={32} step={1} unit="px" onpreview={(v) => previewWindowField('panel_padding', v)} oncommit={(v) => commitWindowField('panel_padding', v)} />

          <button class="timing-link" onclick={() => (selectedSection = 'behavior')}>
            <span><strong>Popup timing</strong><small>Dwell and grace live under Behavior</small></span>
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3 5 5-5 5"></path></svg>
          </button>
        </div>
      </aside>
    </div>
    {:else if selectedSection === 'files'}
    <div class="studio-layout files-studio">
      <section class="surface-stage files-stage" aria-label="Live context menu preview">
        <div class="stage-heading">
          <div>
            <span class="kicker files-kicker">LIVE MENU COMPOSITION</span>
            <h2>Useful, never crowded.</h2>
          </div>
          <span class="renderer-pill files-pill"><i></i> NATIVE</span>
        </div>

        <div class="preview-field files-preview-field" aria-hidden="true">
          <span class="aura aura-one"></span>
          <span class="aura aura-two"></span>
          <div class="native-menu-demo">
            <div class="menu-demo-header"><span class="menu-app-icon">F</span><strong>Files</strong></div>
            <i class="menu-separator"></i>
            <div class="menu-demo-row"><span class="row-glyph windows-glyph"></span><span>Open windows</span><small>2</small></div>
            {#if menus?.media_controls !== false}
              <div class="menu-demo-row provider-row"><span class="row-glyph media-glyph"></span><span>Media controls</span><small>›</small></div>
            {/if}
            <div class="menu-demo-row"><span class="row-glyph launch-glyph"></span><span>New Window</span></div>
            {#if menus?.places_and_devices !== false}
              <div class="menu-demo-row provider-row"><span class="row-glyph places-glyph"></span><span>Places and devices</span><small>›</small></div>
            {/if}
            {#if recentFiles?.enabled !== false}
              <div class="menu-demo-row provider-row recent-demo-row"><span class="row-glyph recent-glyph"></span><span>Recents</span><small>{recentFiles?.limit ?? 10}</small></div>
            {/if}
            <i class="menu-separator"></i>
            <div class="menu-demo-row"><span class="row-glyph pin-glyph"></span><span>Pin to Dock</span></div>
            <div class="menu-demo-row"><span class="row-glyph minimize-glyph"></span><span>Minimize</span></div>
            <div class="menu-demo-row"><span class="row-glyph close-glyph"></span><span>Close</span></div>
          </div>
          <div class="provider-readout media-readout" class:off={menus?.media_controls === false}><i></i><span>Media</span></div>
          <div class="provider-readout places-readout" class:off={menus?.places_and_devices === false}><i></i><span>Places</span></div>
          <div class="provider-readout recents-readout" class:off={recentFiles?.enabled === false}><i></i><span>Recents</span></div>
        </div>

        <div class="contract-state">
          <div class="contract-icon files-contract-icon">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v3H4V5Zm0 5h16v3H4v-3Zm0 5h16v4H4v-4Z"></path></svg>
          </div>
          <div>
            <strong>Lazy provider composition</strong>
            <small>Disabled providers do no menu work; Recent Files remains app-scoped, private, and bounded.</small>
          </div>
          <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
        </div>
      </section>

      <aside class="surface-inspector files-inspector" aria-label="Files and menu controls">
        <div class="inspector-heading">
          <div><h3>Files and menus</h3><p>Applied to the next native menu</p></div>
          <button class="reset-button" onclick={resetFilesMenu} title="Reset files and menu defaults">
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="controls-scroll files-controls">
          <button
            class:on={recentFiles?.enabled !== false}
            class="preview-toggle files-toggle"
            onclick={() => commitFilesMenuField('recent_enabled', recentFiles?.enabled === false)}
            role="switch"
            aria-checked={recentFiles?.enabled !== false}
          >
            <span class="switch-copy"><strong>Recent Files</strong><small>App-specific KActivities history</small></span>
            <span class="switch-track" aria-hidden="true"><i></i></span>
          </button>

          <SurfaceControl label="Items per application" hint="Maximum entries in the Recents submenu" value={recentFiles?.limit ?? 10} min={1} max={10} step={1} onpreview={(v) => previewFilesMenuField('recent_limit', v)} oncommit={(v) => commitFilesMenuField('recent_limit', v)} />

          <div class="files-provider-group">
            <div class="choice-heading"><strong>Optional menu sections</strong><small>Provider-backed items shown when available</small></div>
            <button class:on={menus?.media_controls !== false} onclick={() => commitFilesMenuField('media_controls', menus?.media_controls === false)} role="switch" aria-checked={menus?.media_controls !== false}>
              <span class="provider-icon media-provider-icon">▶</span><span><strong>Media controls</strong><small>MPRIS playback actions</small></span><span class="mini-switch"><i></i></span>
            </button>
            <button class:on={menus?.places_and_devices !== false} onclick={() => commitFilesMenuField('places_and_devices', menus?.places_and_devices === false)} role="switch" aria-checked={menus?.places_and_devices !== false}>
              <span class="provider-icon places-provider-icon">⌂</span><span><strong>Places and devices</strong><small>File-manager locations and mounts</small></span><span class="mini-switch"><i></i></span>
            </button>
          </div>

          <div class="rules-heading">
            <div><strong>Application rules</strong><small>Inherit, always show, or always hide Recents</small></div>
            <span>{Object.keys(recentFiles?.app_overrides ?? {}).length}</span>
          </div>
          <div class="rule-search"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m11.5 11.5 3 3M7 12A5 5 0 1 1 7 2a5 5 0 0 1 0 10Z"></path></svg><input bind:value={appSearch} placeholder="Search pinned and running apps" aria-label="Search applications" /></div>
          <div class="custom-rule-entry"><input bind:value={customAppId} onkeydown={(event) => event.key === 'Enter' && addCustomRule()} placeholder="Desktop app id" aria-label="Desktop application id" /><button onclick={addCustomRule}>Add</button></div>

          <div class="application-rules">
            {#each ruleApplications as application (application.app_id)}
              <div class="application-rule">
                <span class="rule-app-icon">
                  {#if application.icon}<img src={application.icon} alt="" />{:else}{application.name.slice(0, 1).toUpperCase()}{/if}
                </span>
                <span class="rule-app-copy"><strong>{application.name}</strong><small>{application.app_id}</small></span>
                <span class="rule-mode" role="group" aria-label={`Recent Files for ${application.name}`}>
                  <button class:active={recentOverride(application.app_id) === null} onclick={() => setRecentOverride(application.app_id, null)} title="Inherit global setting">Auto</button>
                  <button class:active={recentOverride(application.app_id) === true} onclick={() => setRecentOverride(application.app_id, true)} title="Always show Recent Files">On</button>
                  <button class:active={recentOverride(application.app_id) === false} onclick={() => setRecentOverride(application.app_id, false)} title="Always hide Recent Files">Off</button>
                </span>
              </div>
            {:else}
              <div class="rules-empty">No matching applications</div>
            {/each}
          </div>
        </div>
      </aside>
    </div>
    {:else if selectedSection === 'advanced'}
    <div class="studio-layout advanced-studio">
      <section class="surface-stage advanced-stage" aria-label="Rendering pipeline status">
        <div class="stage-heading">
          <div>
            <span class="kicker advanced-kicker">LIVE RENDERING CONTRACT</span>
            <h2>Every edge, accounted for.</h2>
          </div>
          <span class="renderer-pill advanced-pill" class:error={!compositorReady}><i></i> {compositorReady ? 'VERIFIED' : 'CHECKING'}</span>
        </div>

        <div class="preview-field advanced-preview-field">
          <span class="aura aura-one"></span>
          <span class="aura aura-two"></span>
          <div class="pipeline-source">
            <span>CANONICAL</span>
            <strong>Surface contract</strong>
            <small>revision {revision}</small>
          </div>
          <span class="pipeline-line client-line"></span>
          <span class="pipeline-line preview-line"></span>
          <span class="pipeline-line durable-line"></span>
          <div class="pipeline-node client-node ready">
            <i></i><span><strong>Client surfaces</strong><small>Cairo + fractional alpha</small></span><b>LIVE</b>
          </div>
          <div class="pipeline-node preview-node" class:ready={runtimeStatus?.live_preview?.state === 'ready'} class:error={runtimeStatus?.live_preview?.state === 'error'}>
            <i></i><span><strong>Better Blur SDF</strong><small>Persistent D-Bus preview</small></span><b>{channelLabel(runtimeStatus?.live_preview)}</b>
          </div>
          <div class="pipeline-node durable-node" class:ready={runtimeStatus?.durable_sync?.state === 'ready'} class:error={runtimeStatus?.durable_sync?.state === 'error'}>
            <i></i><span><strong>Durable contract</strong><small>KConfig + KWin reconfigure</small></span><b>{channelLabel(runtimeStatus?.durable_sync)}</b>
          </div>
          <div class="contract-metric plate-metric"><span>PLATE</span><strong>{formatValue(surfaceContract?.plate?.squircle_exponent, 3)}</strong><small>SDF exponent</small></div>
          <div class="contract-metric tooltip-metric"><span>TOOLTIP</span><strong>{formatValue(surfaceContract?.tooltip?.feather, 2)} px</strong><small>AA feather</small></div>
        </div>

        <div class="contract-state advanced-contract-state" class:attention={!compositorReady}>
          <div class="contract-icon advanced-contract-icon">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 4 7v10l8 4 8-4V7l-8-4Zm0 2.2L17.6 8 12 10.8 6.4 8 12 5.2ZM6 9.6l5 2.5v6.3l-5-2.5V9.6Zm7 8.8v-6.3l5-2.5v6.3l-5 2.5Z"></path></svg>
          </div>
          <div>
            <strong>{compositorReady ? 'Client and compositor agree' : 'Validating the rendering contract'}</strong>
            <small>Runtime state comes from the loaded effect and the durable synchronization worker.</small>
          </div>
          <span class="verified" class:attention={!compositorReady}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> {compositorReady ? 'Verified' : 'Inspect'}</span>
        </div>
      </section>

      <aside class="surface-inspector advanced-inspector" aria-label="Runtime diagnostics and advanced actions">
        <div class="inspector-heading">
          <div><h3>Runtime diagnostics</h3><p>Real subsystem state · exact values</p></div>
          <button class="reset-button sync-button" onclick={resyncBetterBlur} title="Re-synchronize Better Blur">
            <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
          </button>
        </div>

        <div class="controls-scroll advanced-controls">
          <div class="runtime-channels">
            <div class="runtime-channel" class:ready={runtimeStatus?.live_preview?.state === 'ready'} class:error={runtimeStatus?.live_preview?.state === 'error'}>
              <span class="runtime-light"><i></i></span>
              <span><strong>Live Better Blur preview</strong><small>{runtimeStatus?.live_preview?.detail ?? 'Waiting for host status.'}</small></span>
              <b>{channelLabel(runtimeStatus?.live_preview)}</b>
            </div>
            <div class="runtime-channel" class:ready={runtimeStatus?.durable_sync?.state === 'ready'} class:error={runtimeStatus?.durable_sync?.state === 'error'}>
              <span class="runtime-light"><i></i></span>
              <span><strong>Durable compositor sync</strong><small>{runtimeStatus?.durable_sync?.detail ?? 'Waiting for host status.'}</small></span>
              <b>{channelLabel(runtimeStatus?.durable_sync)}</b>
            </div>
          </div>

          <div class="capability-group">
            <div class="choice-heading"><strong>Runtime capabilities</strong><small>Detected by the native host</small></div>
            <div class="capability-grid">
              <div class:on={runtimeStatus?.wayland_connection}><i></i><span><strong>Wayland</strong><small>fractional regions</small></span></div>
              <div class:on={runtimeStatus?.settings_surface_mask}><i></i><span><strong>Settings mask</strong><small>input + compositor SDF</small></span></div>
              <div class:on={runtimeStatus?.thumbnail_renderer}><i></i><span><strong>Thumbnailer</strong><small>renderer installed</small></span></div>
              <div class:on={runtimeStatus?.related_webview}><i></i><span><strong>Related view</strong><small>shared WebKit context</small></span></div>
            </div>
          </div>

          <div class="contract-values">
            <div class="choice-heading"><strong>Exact surface contract</strong><small>Normalized values sent to every renderer</small></div>
            <div class="contract-value-group">
              <span class="contract-value-title">Dock plate</span>
              <dl>
                <div><dt>Client radius</dt><dd>{formatValue(surfaceContract?.plate?.client_radius)} px</dd></div>
                <div><dt>Blur radius</dt><dd>{formatValue(surfaceContract?.plate?.blur_radius)} px</dd></div>
                <div><dt>Compensation</dt><dd>{formatValue(surfaceContract?.plate?.blur_compensation)} px</dd></div>
                <div><dt>Cubic K</dt><dd>{formatValue(surfaceContract?.plate?.cubic_k, 4)}</dd></div>
                <div><dt>SDF exponent</dt><dd>{formatValue(surfaceContract?.plate?.squircle_exponent, 4)}</dd></div>
              </dl>
            </div>
            <div class="contract-value-group">
              <span class="contract-value-title">Pointed tooltip</span>
              <dl>
                <div><dt>Body / arrow</dt><dd>{formatValue(surfaceContract?.tooltip?.body_radius)} / {formatValue(surfaceContract?.tooltip?.arrow_height)} px</dd></div>
                <div><dt>Half / shoulder</dt><dd>{formatValue(surfaceContract?.tooltip?.arrow_half)} / {formatValue(surfaceContract?.tooltip?.shoulder)} px</dd></div>
                <div><dt>Tip / inset</dt><dd>{formatValue(surfaceContract?.tooltip?.tip_radius)} / {formatValue(surfaceContract?.tooltip?.inset)} px</dd></div>
                <div><dt>AA feather</dt><dd>{formatValue(surfaceContract?.tooltip?.feather)} px</dd></div>
              </dl>
            </div>
            <div class="contract-value-group settings-contract-values">
              <span class="contract-value-title">Settings surface</span>
              <dl>
                <div><dt>Geometry</dt><dd>{settingsContract.width} × {settingsContract.height}</dd></div>
                <div><dt>Radius / K</dt><dd>{formatValue(settingsContract.radius)} / {formatValue(settingsContract.cubic_k, 4)}</dd></div>
              </dl>
            </div>
          </div>

          <div class="advanced-actions">
            <button class="primary-action" onclick={resyncBetterBlur}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg><span><strong>Re-synchronize</strong><small>Preview + durable contract</small></span></button>
            <button onclick={reloadDock}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M9 3v6l4 2M4 5.5A6 6 0 1 0 6 3.8"></path></svg><span><strong>Reload dock UI</strong><small>Keep the native host running</small></span></button>
            <button onclick={openInspector}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M3 4h12v9H3V4Zm3 11h6M9 13v2"></path></svg><span><strong>Dock Web Inspector</strong><small>Includes __magProfile()</small></span></button>
            <button onclick={copyDiagnostics}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M6 5V3h8v10h-2M4 5h8v10H4V5Z"></path></svg><span><strong>{copyState === 'copied' ? 'Copied' : copyState === 'failed' ? 'Copy failed' : 'Copy diagnostics'}</strong><small>Runtime + canonical state</small></span></button>
          </div>
        </div>
      </aside>
    </div>
    {/if}
  </section>
</main>
