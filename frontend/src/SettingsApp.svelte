<script>
  import Palette from '@lucide/svelte/icons/palette';
  import PanelsTopLeft from '@lucide/svelte/icons/panels-top-left';
  import Rocket from '@lucide/svelte/icons/rocket';
  import GalleryHorizontalEnd from '@lucide/svelte/icons/gallery-horizontal-end';
  import Menu from '@lucide/svelte/icons/menu';
  import StacksIcon from './lib/settings/StacksIcon.svelte';
  import Wrench from '@lucide/svelte/icons/wrench';
  import Bookmark from '@lucide/svelte/icons/bookmark';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { createPatchChannel } from './lib/settings-channel.js';
  import { changedSections } from './lib/settings-baseline.js';
  import { attachScrollFx } from './lib/settings/scroll-fx.js';
  import { tip } from './lib/settings/tooltip.js';
  import { fade } from 'svelte/transition';
  import OverlayScrollbar from './lib/settings/OverlayScrollbar.svelte';
  import AppearanceSection from './lib/settings/AppearanceSection.svelte';
  import LayoutSection from './lib/settings/LayoutSection.svelte';
  import BehaviorSection from './lib/settings/BehaviorSection.svelte';
  import PreviewsSection from './lib/settings/PreviewsSection.svelte';
  import FilesSection from './lib/settings/FilesSection.svelte';
  import StacksSection from './lib/settings/StacksSection.svelte';
  import AdvancedSection from './lib/settings/AdvancedSection.svelte';
  import PresetsSection from './lib/settings/PresetsSection.svelte';
  import UpdatesSection from './lib/settings/UpdatesSection.svelte';
  import Wordmark from './lib/settings/Wordmark.svelte';

  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  let selectedSection = $state('appearance');
  let applicationCatalog = $state([]);
  let contentElement = $state(null);
  let sectionScroller = $state(null);
  let runtimeStatus = $state(null);
  let updatesStatus = $state(null);
  let presetNotice = $state(null);
  let viewportWidth = $state(window.innerWidth);
  let viewportHeight = $state(window.innerHeight);
  let chromeHovered = $state(false);

  const config = $derived(snapshot?.config);
  const baseline = $derived(snapshot?.baseline);
  const sectionChanges = $derived(changedSections(config, baseline));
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
    stacks: 'Stacks',
    advanced: 'Advanced',
    presets: 'Presets',
    updates: 'Updates',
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
  const stacksChannel = createPatchChannel(send, {
    previewType: 'stackspreview',
    commitType: 'stackscommit',
    resetType: 'resetstacks',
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
    applyUpdatesStatus: (next) => {
      updatesStatus = next && typeof next === 'object' ? next : updatesStatus;
    },
    // File-chooser results that never reached a dialog (a finished export, an
    // unreadable or foreign file). Self-clearing: it reports one action, and a
    // stale line beside the buttons reads as current state.
    applyPresetNotice: (next) => {
      clearTimeout(noticeTimer);
      presetNotice = next && typeof next === 'object' ? next : null;
      if (presetNotice) noticeTimer = setTimeout(() => { presetNotice = null; }, 9000);
    },
  };

  let noticeTimer = 0;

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
    { id: 'appearance', label: 'Appearance', icon: Palette },
    { id: 'layout', label: 'Layout', icon: PanelsTopLeft },
    { id: 'behavior', label: 'Behavior', icon: Rocket },
    { id: 'previews', label: 'Window previews', icon: GalleryHorizontalEnd },
    { id: 'files', label: 'Files and menus', icon: Menu },
    { id: 'stacks', label: 'Stacks', icon: StacksIcon },
    { id: 'presets', label: 'Presets', icon: Bookmark },
    { id: 'advanced', label: 'Advanced', icon: Wrench },
    { id: 'updates', label: 'Updates', icon: RefreshCw },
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

  function zoom() {
    send({ type: 'zoom' });
  }

  function viewportChanged() {
    viewportWidth = window.innerWidth;
    viewportHeight = window.innerHeight;
    // A zoom/resize moves the layout under a stationary cursor; WebKit won't
    // re-resolve :hover, so drop the lit state and let the next move re-light.
    chromeHovered = false;
  }

  function keydown(event) {
    if (event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={keydown} onresize={viewportChanged} />

<main
  class="settings-shell"
  style={`--settings-surface-radius: ${shellRadius}px`}
  aria-label="Surfboard Settings"
>
  <div class="resize-handles" aria-hidden="true">
    <span class="resize-n"></span><span class="resize-e"></span>
    <span class="resize-s"></span><span class="resize-w"></span>
    <span class="resize-nw"></span><span class="resize-ne"></span>
    <span class="resize-se"></span><span class="resize-sw"></span>
  </div>
  <aside class="sidebar bg-black/20">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="window-chrome"
      class:is-hovered={chromeHovered}
      aria-label="Window controls"
      onpointerenter={() => (chromeHovered = true)}
      onpointerleave={() => (chromeHovered = false)}
    >
      <button use:tip={'Close'} class="window-dot flex items-center justify-center p-0.5 close-dot text-black/50" onclick={close} aria-label="Close Settings">
        <svg xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke="currentColor" class="size-4 stroke-4"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18 18 6M6 6l12 12" /></svg>
      </button>
      <button use:tip={'Minimize'} class="window-dot flex items-center justify-center p-0 minimize-dot" onclick={minimize} aria-label="Minimize Settings">
        <svg class="size-full stroke-black/50" viewBox="0 0 10 10" aria-hidden="true" stroke-width="1.5"><path d="M2.3 5h5.4"></path></svg>
      </button>
      <button use:tip={'Zoom'} class="window-dot flex items-center justify-center p-px neutral-dot text-black/50 rotate-y-180" onclick={zoom} aria-label="Zoom Settings to full height">
        <svg width="143" height="143" viewBox="0 0 143 143" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M108.242 32.8833C108.797 32.8817 109.247 33.3317 109.245 33.8862L109.092 87.5891C109.09 88.4786 108.014 88.9223 107.385 88.2933L53.8351 34.7432C53.2061 34.1142 53.6498 33.0387 54.5394 33.0361L108.242 32.8833Z" fill="currentColor"/><path d="M33.8862 109.245C33.3317 109.247 32.8818 108.797 32.8833 108.242L33.0361 54.5394C33.0387 53.6499 34.1142 53.2061 34.7432 53.8351L88.2933 107.385C88.9223 108.014 88.4786 109.09 87.5891 109.092L33.8862 109.245Z" fill="currentColor"/></svg>
      </button>
    </div>

    <div class="brand">
      <Wordmark height={19} />
    </div>

    <nav aria-label="Settings sections">
      {#each sections as section}
        <button
          class:active={section.id === selectedSection}
          class="mb-0.5"
          onclick={() => (selectedSection = section.id)}
        >
          <section.icon size={16} strokeWidth={2} aria-hidden="true" />
          <span>{section.label}</span>
          {#if sectionChanges[section.id]}<i class="nav-changed-dot" aria-label="Contains changes" in:fade={{ duration: 150 }} out:fade={{ duration: 200 }}></i>{/if}
        </button>
      {/each}
    </nav>

    <div class="sidebar-footer" class:connected={snapshot !== null}>
      <i class="status-dot" aria-hidden="true"></i>
      <span class="status-label">{snapshot ? 'Dock connected' : 'Waiting for dock…'}</span>
    </div>
  </aside>

  <section class="content bg-black/50" bind:this={contentElement}>
    <header class="topbar">
      <div class="title-block">
        <h1>{sectionTitle}</h1>
      </div>
    </header>

    {#if !config || !baseline}
      <div class="connecting-state">Waiting for the dock host…</div>
    {:else if selectedSection === 'appearance'}
      <AppearanceSection
        surface={config.surfaces}
        baseline={baseline.surfaces}
        channel={surfaceChannel}
        behavior={config.behavior}
        behaviorBaseline={baseline.behavior}
        {behaviorChannel}
      />
    {:else if selectedSection === 'layout'}
      <LayoutSection layout={config.layout} baseline={baseline.layout} channel={layoutChannel} />
    {:else if selectedSection === 'behavior'}
      <BehaviorSection
        behavior={config.behavior}
        baseline={baseline.behavior}
        {dockMode}
        baselineDockMode={baseline.dock_mode}
        ondockmode={setDockMode}
        channel={behaviorChannel}
      />
    {:else if selectedSection === 'previews'}
      <PreviewsSection
        windowPreviews={config.window_previews}
        baseline={baseline.window_previews}
        previewSingleWindow={config.thumb_single_window ?? false}
        baselineSingleWindow={baseline.thumb_single_window ?? false}
        onsetsingle={setPreviewSingle}
        onnavigate={(section) => (selectedSection = section)}
        channel={windowPreviewChannel}
      />
    {:else if selectedSection === 'files'}
      <FilesSection
        recentFiles={config.recent_files}
        menus={config.menus}
        baselineRecentFiles={baseline.recent_files}
        baselineMenus={baseline.menus}
        {applicationCatalog}
        onrecentoverride={setRecentOverride}
        channel={filesMenuChannel}
      />
    {:else if selectedSection === 'stacks'}
      <StacksSection
        stacks={config.stacks}
        baseline={baseline.stacks}
        baselinePlate={baseline.surfaces.plate}
        channel={stacksChannel}
      />
    {:else if selectedSection === 'advanced'}
      <AdvancedSection
        {snapshot}
        {runtimeStatus}
        {settingsContract}
        onresync={() => send({ type: 'resyncbetterblur' })}
        onreload={() => send({ type: 'reloaddock' })}
        onrestart={() => send({ type: 'restartsurfboard' })}
        oninspector={() => send({ type: 'inspector' })}
      />
    {:else if selectedSection === 'presets'}
      <PresetsSection
        presets={snapshot.presets ?? []}
        presetsDir={snapshot.presets_dir ?? ''}
        activePreset={config.active_preset ?? null}
        changed={sectionChanges.presets ?? false}
        onsavepreset={(name) => send({ type: 'savepreset', name })}
        onloadpreset={(name) => send({ type: 'loadpreset', name })}
        ondeletepreset={(name) => send({ type: 'deletepreset', name })}
        onloaddefaults={() => send({ type: 'loaddefaults' })}
        onexportpreset={(name, includePins) => send(name
          ? { type: 'exportpreset', name, include_pins: includePins === true }
          : { type: 'exportpreset', include_pins: includePins === true })}
        onimportpreset={() => send({ type: 'importpreset' })}
        onrescanpresets={() => send({ type: 'rescanpresets' })}
        notice={presetNotice}
      />
    {:else if selectedSection === 'updates'}
      <UpdatesSection
        status={updatesStatus}
        onopenurl={(url) => send({ type: 'openurl', url })}
        oncheck={() => send({ type: 'checkupdates' })}
      />
    {/if}
    <OverlayScrollbar scroller={sectionScroller} />
  </section>
</main>
