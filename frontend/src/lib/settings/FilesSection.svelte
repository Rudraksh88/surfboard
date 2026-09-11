<script>
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';
  import PopupButton from './PopupButton.svelte';
  import { tip } from './tooltip.js';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import ChangedDot from './ChangedDot.svelte';

  let { recentFiles, menus, baselineRecentFiles, baselineMenus, applicationCatalog, onrecentoverride, channel } = $props();

  const recentsChanged = $derived(
    recentFiles.enabled !== baselineRecentFiles.enabled || recentFiles.limit !== baselineRecentFiles.limit,
  );
  const menusChanged = $derived(
    menus.arrows !== baselineMenus.arrows ||
      menus.media_controls !== baselineMenus.media_controls ||
      menus.places_and_devices !== baselineMenus.places_and_devices,
  );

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
    for (const appId of Object.keys(baselineRecentFiles.app_overrides ?? {})) {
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

  function overrideValue(appId) {
    const current = recentOverride(appId);
    return current === null ? 'auto' : current ? 'on' : 'off';
  }

  function baselineOverride(appId) {
    const overrides = baselineRecentFiles.app_overrides ?? {};
    return Object.prototype.hasOwnProperty.call(overrides, appId) ? overrides[appId] : null;
  }

  function setOverride(appId, mode) {
    onrecentoverride(appId, mode === 'auto' ? null : mode === 'on');
  }

  function addCustomRule() {
    const appId = customAppId.trim();
    if (!appId) return;
    onrecentoverride(appId, true);
    customAppId = '';
    appSearch = '';
  }
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Recent files</h2></div>
      <button class="ghost-button" disabled={!recentsChanged} onclick={() => channel.commitPatch({ recent_enabled: baselineRecentFiles.enabled !== false, recent_limit: baselineRecentFiles.limit })} use:tip={recentsChanged ? 'Restore recent files baseline' : 'Recent files match the preset baseline'} aria-label="Restore recent files baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Recent files">
      <ToggleRow
        label="Show Recent Files"
        hint="App-specific document history in dock menus"
        checked={recentFiles.enabled !== false}
        changed={recentFiles.enabled !== baselineRecentFiles.enabled} baseline={baselineRecentFiles.enabled}
        onchange={() => channel.commit('recent_enabled', recentFiles.enabled === false)}
      />
      <SliderRow label="Items per application" hint="Maximum entries in the Recents submenu" value={recentFiles.limit} min={1} max={10} step={1} changed={recentFiles.limit !== baselineRecentFiles.limit} baseline={baselineRecentFiles.limit} onpreview={(v) => channel.preview('recent_limit', v)} oncommit={(v) => channel.commit('recent_limit', v)} />
    </section>
    <p class="group-footnote">History stays app-scoped and private; disabled apps contribute no menu work.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Context menus</h2></div>
      <button class="ghost-button" disabled={!menusChanged} onclick={() => channel.commitPatch({ arrows: baselineMenus.arrows === true, media_controls: baselineMenus.media_controls !== false, places_and_devices: baselineMenus.places_and_devices !== false })} use:tip={menusChanged ? 'Restore menu baseline' : 'Menus match the preset baseline'} aria-label="Restore menu baseline">
        <RotateCcw aria-hidden="true" />
      </button>
    </header>
    <section class="group" aria-label="Context menus">
      <ToggleRow
        label="Show menu arrows"
        hint="Point context menus toward their dock icons"
        checked={menus.arrows === true}
        changed={menus.arrows !== baselineMenus.arrows} baseline={baselineMenus.arrows}
        onchange={(value) => channel.commit('arrows', value)}
      />
      <ToggleRow
        label="Media controls"
        hint="MPRIS playback actions when an app is playing"
        checked={menus.media_controls !== false}
        changed={menus.media_controls !== baselineMenus.media_controls} baseline={baselineMenus.media_controls}
        onchange={() => channel.commit('media_controls', menus.media_controls === false)}
      />
      <ToggleRow
        label="Places and devices"
        hint="File-manager locations and mounted drives"
        checked={menus.places_and_devices !== false}
        changed={menus.places_and_devices !== baselineMenus.places_and_devices} baseline={baselineMenus.places_and_devices}
        onchange={() => channel.commit('places_and_devices', menus.places_and_devices === false)}
      />
    </section>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Per-app Recent Files</h2></div>
      <span class="rules-count">{Object.keys(recentFiles.app_overrides ?? {}).length} rules</span>
    </header>
    <section class="group" aria-label="Per-application rules">
      <div class="field-row">
        <div class="text-field search-field">
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m11.5 11.5 3 3M7 12A5 5 0 1 1 7 2a5 5 0 0 1 0 10Z"></path></svg>
          <input bind:value={appSearch} placeholder="Search apps" aria-label="Search applications" />
        </div>
        <div class="text-field id-field">
          <input bind:value={customAppId} onkeydown={(event) => event.key === 'Enter' && addCustomRule()} placeholder="Add desktop app id" aria-label="Desktop application id" />
        </div>
        <button class="push-button transition-all duration-200 ease-out" onclick={addCustomRule}>Add</button>
      </div>

      {#each ruleApplications as application (application.app_id)}
        <div class="app-rule">
          <span class="app-icon">
            {#if application.icon}<img src={application.icon} alt="" />{:else}{application.name.slice(0, 1).toUpperCase()}{/if}
          </span>
          <span class="row-copy">
            <span class="app-label">
              <strong>{application.name}</strong>
              <ChangedDot changed={recentOverride(application.app_id) !== baselineOverride(application.app_id)} baseline={baselineOverride(application.app_id)} />
            </span>
            <small>{application.app_id}</small>
          </span>
          <PopupButton
            compact
            label={`Recent Files for ${application.name}`}
            value={overrideValue(application.app_id)}
            options={[
              { value: 'auto', label: 'Automatic' },
              { value: 'on', label: 'Always on' },
              { value: 'off', label: 'Always off' },
            ]}
            onchange={(mode) => setOverride(application.app_id, mode)}
          />
        </div>
      {:else}
        <div class="rules-empty">No matching applications</div>
      {/each}
    </section>
    <p class="group-footnote">Per-app rules override the global Recent Files switch.</p>
  </div>
</div>

<style>
  .rules-count { color: var(--ink-lo); font-size: 11px; font-weight: 510; }

  .field-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    padding: 9px 14px;
  }
  .text-field {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 8px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
    transition: border-color 120ms ease, box-shadow 120ms ease;
  }
  .text-field:focus-within {
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .text-field svg { flex: 0 0 12px; width: 12px; height: 12px; fill: none; stroke: var(--ink-lo); stroke-width: 1.4; stroke-linecap: round; }
  .text-field input {
    min-width: 0;
    flex: 1;
    border: 0;
    outline: 0;
    padding: 0;
    color: var(--ink-hi);
    background: transparent;
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .text-field input::placeholder { color: var(--ink-lo); }
  .push-button {
    height: 24px;
    padding: 0 14px;
    border: 0;
    border-radius: var(--control-radius);
    color: var(--ink-hi);
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
    font-size: 12px;
    font-weight: 510;
    cursor: default;
  }
  .push-button:hover { background: rgba(255, 255, 255, 0.13); }
  .push-button:active { background: rgba(255, 255, 255, 0.17); }

  .app-rule {
    min-height: 42px;
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
  }
  :global(.group > *) + .app-rule { border-top: 1px solid var(--hairline); }
  .app-icon {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: 6px;
    color: var(--ink);
    background: rgba(255, 255, 255, 0.08);
    font-size: 11px;
    font-weight: 600;
  }
  .app-icon img { width: 20px; height: 20px; object-fit: contain; }
  .row-copy { min-width: 0; display: grid; gap: 1px; }
  .app-label { min-width: 0; display: flex; align-items: center; gap: 7px; }
  .app-rule strong {
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .app-rule small {
    overflow: hidden;
    color: var(--ink-lo);
    font-family: var(--font-mono);
    font-weight: 600;
    font-feature-settings: 'zero';
    letter-spacing: 0.03em;
    font-size: 10px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .rules-empty {
    min-height: 42px;
    display: grid;
    place-items: center;
    color: var(--ink-lo);
    font-size: 12px;
  }
  :global(.group > *) + .rules-empty { border-top: 1px solid var(--hairline); }
</style>
