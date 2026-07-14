<script>
  import SurfaceControl from '../SurfaceControl.svelte';

  let { recentFiles, menus, applicationCatalog, onrecentoverride, channel } = $props();

  let appSearch = $state('');
  let customAppId = $state('');

  const ruleApplications = $derived.by(() => {
    const applications = new Map(
      applicationCatalog.map((application) => [application.app_id, application]),
    );
    for (const appId of Object.keys(recentFiles.app_overrides ?? {})) {
      if (!applications.has(appId)) {
        applications.set(appId, { app_id: appId, name: appId, icon: null });
      }
    }
    const query = appSearch.trim().toLowerCase();
    return [...applications.values()]
      .filter((application) => !query || application.name.toLowerCase().includes(query) || application.app_id.toLowerCase().includes(query))
      .sort((a, b) => a.name.localeCompare(b.name));
  });

  function recentOverride(appId) {
    const overrides = recentFiles.app_overrides ?? {};
    return Object.prototype.hasOwnProperty.call(overrides, appId) ? overrides[appId] : null;
  }

  function addCustomRule() {
    const appId = customAppId.trim();
    if (!appId) return;
    onrecentoverride(appId, true);
    customAppId = '';
    appSearch = '';
  }
</script>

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
        {#if menus.media_controls !== false}
          <div class="menu-demo-row provider-row"><span class="row-glyph media-glyph"></span><span>Media controls</span><small>›</small></div>
        {/if}
        <div class="menu-demo-row"><span class="row-glyph launch-glyph"></span><span>New Window</span></div>
        {#if menus.places_and_devices !== false}
          <div class="menu-demo-row provider-row"><span class="row-glyph places-glyph"></span><span>Places and devices</span><small>›</small></div>
        {/if}
        {#if recentFiles.enabled !== false}
          <div class="menu-demo-row provider-row recent-demo-row"><span class="row-glyph recent-glyph"></span><span>Recents</span><small>{recentFiles.limit}</small></div>
        {/if}
        <i class="menu-separator"></i>
        <div class="menu-demo-row"><span class="row-glyph pin-glyph"></span><span>Pin to Dock</span></div>
        <div class="menu-demo-row"><span class="row-glyph minimize-glyph"></span><span>Minimize</span></div>
        <div class="menu-demo-row"><span class="row-glyph close-glyph"></span><span>Close</span></div>
      </div>
      <div class="provider-readout media-readout" class:off={menus.media_controls === false}><i></i><span>Media</span></div>
      <div class="provider-readout places-readout" class:off={menus.places_and_devices === false}><i></i><span>Places</span></div>
      <div class="provider-readout recents-readout" class:off={recentFiles.enabled === false}><i></i><span>Recents</span></div>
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
      <button class="reset-button" onclick={() => channel.reset()} title="Reset files and menu defaults">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </div>

    <div class="controls-scroll files-controls">
      <button
        class:on={recentFiles.enabled !== false}
        class="preview-toggle files-toggle"
        onclick={() => channel.commit('recent_enabled', recentFiles.enabled === false)}
        role="switch"
        aria-checked={recentFiles.enabled !== false}
      >
        <span class="switch-copy"><strong>Recent Files</strong><small>App-specific KActivities history</small></span>
        <span class="switch-track" aria-hidden="true"><i></i></span>
      </button>

      <SurfaceControl label="Items per application" hint="Maximum entries in the Recents submenu" value={recentFiles.limit} min={1} max={10} step={1} onpreview={(v) => channel.preview('recent_limit', v)} oncommit={(v) => channel.commit('recent_limit', v)} />

      <div class="files-provider-group">
        <div class="choice-heading"><strong>Optional menu sections</strong><small>Provider-backed items shown when available</small></div>
        <button class:on={menus.media_controls !== false} onclick={() => channel.commit('media_controls', menus.media_controls === false)} role="switch" aria-checked={menus.media_controls !== false}>
          <span class="provider-icon media-provider-icon">▶</span><span><strong>Media controls</strong><small>MPRIS playback actions</small></span><span class="mini-switch"><i></i></span>
        </button>
        <button class:on={menus.places_and_devices !== false} onclick={() => channel.commit('places_and_devices', menus.places_and_devices === false)} role="switch" aria-checked={menus.places_and_devices !== false}>
          <span class="provider-icon places-provider-icon">⌂</span><span><strong>Places and devices</strong><small>File-manager locations and mounts</small></span><span class="mini-switch"><i></i></span>
        </button>
      </div>

      <div class="rules-heading">
        <div><strong>Application rules</strong><small>Inherit, always show, or always hide Recents</small></div>
        <span>{Object.keys(recentFiles.app_overrides ?? {}).length}</span>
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
              <button class:active={recentOverride(application.app_id) === null} onclick={() => onrecentoverride(application.app_id, null)} title="Inherit global setting">Auto</button>
              <button class:active={recentOverride(application.app_id) === true} onclick={() => onrecentoverride(application.app_id, true)} title="Always show Recent Files">On</button>
              <button class:active={recentOverride(application.app_id) === false} onclick={() => onrecentoverride(application.app_id, false)} title="Always hide Recent Files">Off</button>
            </span>
          </div>
        {:else}
          <div class="rules-empty">No matching applications</div>
        {/each}
      </div>
    </div>
  </aside>
</div>
