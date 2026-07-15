<script>
  import PaintBrush from 'phosphor-svelte/lib/PaintBrush';
  import Layout from 'phosphor-svelte/lib/Layout';
  import Sliders from 'phosphor-svelte/lib/Sliders';
  import AppWindow from 'phosphor-svelte/lib/AppWindow';
  import FolderOpen from 'phosphor-svelte/lib/FolderOpen';
  import Wrench from 'phosphor-svelte/lib/Wrench';
  import { createPatchChannel } from './lib/settings-channel.js';
  import { attachScrollFx } from './lib/settings/scroll-fx.js';
  import OverlayScrollbar from './lib/settings/OverlayScrollbar.svelte';
  import AppearanceSection from './lib/settings/AppearanceSection.svelte';
  import LayoutSection from './lib/settings/LayoutSection.svelte';
  import BehaviorSection from './lib/settings/BehaviorSection.svelte';
  import PreviewsSection from './lib/settings/PreviewsSection.svelte';
  import FilesSection from './lib/settings/FilesSection.svelte';
  import AdvancedSection from './lib/settings/AdvancedSection.svelte';

  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  let selectedSection = $state('appearance');
  let applicationCatalog = $state([]);
  let contentElement = $state(null);
  let sectionScroller = $state(null);
  let runtimeStatus = $state(null);
  let viewportWidth = $state(window.innerWidth);
  let viewportHeight = $state(window.innerHeight);

  const config = $derived(snapshot?.config);
  const dockMode = $derived(config?.dock_mode ?? 'floating');
  const shellRadius = $derived(snapshot?.settings_surface?.radius ?? 20);
  const settingsContract = $derived({
    ...(snapshot?.surface_contract?.settings ?? {}),
    width: viewportWidth,
    height: viewportHeight,
  });
  const sectionTitle = $derived({
    appearance: 'Appearance',
    layout: 'Layout',
    behavior: 'Behavior',
    previews: 'Window previews',
    files: 'Files and menus',
    advanced: 'Advanced',
  }[selectedSection] ?? 'Settings');

  const surfaceChannel = createPatchChannel(send, {
    previewType: 'surfacepreview',
    commitType: 'surfacecommit',
    resetType: 'resetsurface',
  });
  const layoutChannel = createPatchChannel(send, {
    previewType: 'layoutpreview',
    commitType: 'layoutcommit',
    resetType: 'resetlayout',
  });
  const behaviorChannel = createPatchChannel(send, {
    previewType: 'behaviorpreview',
    commitType: 'behaviorcommit',
    resetType: 'resetbehavior',
  });
  const windowPreviewChannel = createPatchChannel(send, {
    previewType: 'previewsettingspreview',
    commitType: 'previewsettingscommit',
    resetType: 'resetpreviewsettings',
  });
  const filesMenuChannel = createPatchChannel(send, {
    previewType: 'filesmenupreview',
    commitType: 'filesmenucommit',
    resetType: 'resetfilesmenu',
  });

  const hostApi = {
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

  $effect(() => {
    window.__settings = hostApi;
    send({ type: 'ready' });
    return () => {
      if (window.__settings === hostApi) delete window.__settings;
    };
  });

  // re-find the scroll column whenever the section (or connection) changes
  $effect(() => {
    void selectedSection;
    void snapshot;
    sectionScroller = contentElement?.querySelector('.section-column') ?? null;
  });

  $effect(() => {
    if (!sectionScroller || !contentElement) return;
    return attachScrollFx(sectionScroller, contentElement);
  });

  const sections = [
    { id: 'appearance', label: 'Appearance', icon: PaintBrush },
    { id: 'layout', label: 'Layout', icon: Layout },
    { id: 'behavior', label: 'Behavior', icon: Sliders },
    { id: 'previews', label: 'Window previews', icon: AppWindow },
    { id: 'files', label: 'Files and menus', icon: FolderOpen },
    { id: 'advanced', label: 'Advanced', icon: Wrench },
  ];

  function setDockMode(mode) {
    if (mode !== dockMode) send({ type: 'dockmode', mode });
  }

  function setPreviewSingle(enabled) {
    if (enabled !== (config?.thumb_single_window ?? false)) {
      send({ type: 'setpreviewsingle', enabled });
    }
  }

  function setRecentOverride(appId, enabled) {
    send({ type: 'recentoverride', app_id: appId, enabled });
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
      <button class="window-dot close-dot" onclick={close} aria-label="Close Settings">
        <svg viewBox="0 0 10 10" aria-hidden="true"><path d="m2.6 2.6 4.8 4.8m0-4.8-4.8 4.8"></path></svg>
      </button>
      <button class="window-dot minimize-dot" onclick={minimize} aria-label="Minimize Settings">
        <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.3 5h5.4"></path></svg>
      </button>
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
          class="mb-0.5"
          title={section.label}
          onclick={() => (selectedSection = section.id)}
        >
          <section.icon size={16} weight="fill" aria-hidden="true" />
          <span>{section.label}</span>
        </button>
      {/each}
    </nav>

    <div class="sidebar-footer" class:connected={snapshot !== null}>
      <i class="status-dot" aria-hidden="true"></i>
      <span class="status-label">{snapshot ? 'Dock connected' : 'Waiting for dock…'}</span>
    </div>
  </aside>

  <section class="content" bind:this={contentElement}>
    <header class="topbar">
      <div class="title-block">
        <h1>{sectionTitle}</h1>
      </div>
    </header>

    {#if !config}
      <div class="connecting-state">Waiting for the dock host…</div>
    {:else if selectedSection === 'appearance'}
      <AppearanceSection surface={config.surfaces} channel={surfaceChannel} />
    {:else if selectedSection === 'layout'}
      <LayoutSection layout={config.layout} channel={layoutChannel} />
    {:else if selectedSection === 'behavior'}
      <BehaviorSection
        behavior={config.behavior}
        {dockMode}
        ondockmode={setDockMode}
        channel={behaviorChannel}
      />
    {:else if selectedSection === 'previews'}
      <PreviewsSection
        windowPreviews={config.window_previews}
        previewSingleWindow={config.thumb_single_window ?? false}
        onsetsingle={setPreviewSingle}
        onnavigate={(section) => (selectedSection = section)}
        channel={windowPreviewChannel}
      />
    {:else if selectedSection === 'files'}
      <FilesSection
        recentFiles={config.recent_files}
        menus={config.menus}
        {applicationCatalog}
        onrecentoverride={setRecentOverride}
        channel={filesMenuChannel}
      />
    {:else if selectedSection === 'advanced'}
      <AdvancedSection
        {snapshot}
        {runtimeStatus}
        {settingsContract}
        onresync={() => send({ type: 'resyncbetterblur' })}
        onreload={() => send({ type: 'reloaddock' })}
        oninspector={() => send({ type: 'inspector' })}
      />
    {/if}
    <OverlayScrollbar scroller={sectionScroller} />
  </section>
</main>
