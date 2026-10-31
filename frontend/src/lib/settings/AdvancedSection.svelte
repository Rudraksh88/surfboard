<script>
  import DetailRow from './DetailRow.svelte';
  import { tip } from './tooltip.js';

  let { snapshot, runtimeStatus, settingsContract, onresync, onreload, onrestart, oninspector } = $props();

  let copyState = $state('idle');
  let copyReset = 0;

  const config = $derived(snapshot.config);
  const revision = $derived(snapshot.revision ?? 0);
  const surfaceContract = $derived(snapshot.surface_contract);

  $effect(() => () => clearTimeout(copyReset));

  function channelStatus(channel) {
    if (channel?.state === 'ready') return 'ok';
    if (channel?.state === 'error') return 'error';
    return 'wait';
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
      dock_mode: config.dock_mode,
      layout: config.layout,
      behavior: config.behavior,
      window_previews: config.window_previews,
      menus: config.menus,
      recent_files: config.recent_files,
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
    clearTimeout(copyReset);
    copyReset = setTimeout(() => (copyState = 'idle'), 1800);
  }
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Maintenance</h2></div>
    </header>
    <section class="group" aria-label="Maintenance actions">
      <div class="action-row">
        <button class="push-button" onclick={onreload}>Reload Dock UI</button>
        <button class="push-button" onclick={onrestart}>Restart Surfboard</button>
        {#if runtimeStatus?.web_inspector}
          <button class="push-button" onclick={oninspector}>Open Web Inspector</button>
        {/if}
        <button class="push-button" onclick={onresync}>Re-synchronize</button>
        <button class="push-button" onclick={copyDiagnostics}>
          {copyState === 'copied' ? 'Copied' : copyState === 'failed' ? 'Copy Failed' : 'Copy Diagnostics'}
        </button>
      </div>
    </section>
    <p class="group-footnote">Reload Dock UI refreshes pins and the frontend while keeping native helpers alive; Restart replaces the complete service and its helpers.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Compositor synchronization</h2></div>
      <button class="ghost-button" onclick={onresync} use:tip={'Re-synchronize Better Blur'} aria-label="Re-synchronize Better Blur">
        <svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg>
      </button>
    </header>
    <section class="group" aria-label="Compositor channels">
      <DetailRow
        label="Live blur preview"
        hint={runtimeStatus?.live_preview?.detail ?? 'Waiting for host status.'}
        detail={channelLabel(runtimeStatus?.live_preview)}
        status={channelStatus(runtimeStatus?.live_preview)}
      />
      <DetailRow
        label="Durable compositor sync"
        hint={runtimeStatus?.durable_sync?.detail ?? 'Waiting for host status.'}
        detail={channelLabel(runtimeStatus?.durable_sync)}
        status={channelStatus(runtimeStatus?.durable_sync)}
      />
    </section>
    <p class="group-footnote">Runtime state comes from the loaded Better Blur effect and the durable KConfig worker, revision {revision}.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Runtime capabilities</h2></div>
    </header>
    <section class="group" aria-label="Runtime capabilities">
      <DetailRow label="Settings surface mask" hint="Direct input + compositor SDF" detail={runtimeStatus?.settings_surface_mask ? 'Active' : 'Unavailable'} status={runtimeStatus?.settings_surface_mask ? 'ok' : 'wait'} />
      <DetailRow label="Thumbnail renderer" hint="PipeWire preview helper" detail={runtimeStatus?.thumbnail_renderer ? 'Installed' : 'Missing'} status={runtimeStatus?.thumbnail_renderer ? 'ok' : 'wait'} />
    </section>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Surface contract</h2></div>
    </header>
    <section class="group" aria-label="Exact surface contract values">
      <DetailRow mono label="Plate radius / blur" detail={`${formatValue(surfaceContract?.plate?.client_radius)} / ${formatValue(surfaceContract?.plate?.blur_radius)} px`} />
      <DetailRow mono label="Plate compensation" detail={`${formatValue(surfaceContract?.plate?.blur_compensation)} px`} />
      <DetailRow mono label="Plate K / exponent" detail={`${formatValue(surfaceContract?.plate?.cubic_k, 4)} / ${formatValue(surfaceContract?.plate?.squircle_exponent, 4)}`} />
      <DetailRow mono label="Tooltip style / K / exponent" detail={`${surfaceContract?.tooltip?.outline_style ?? '—'} / ${formatValue(surfaceContract?.tooltip?.cubic_k, 4)} / ${formatValue(surfaceContract?.tooltip?.squircle_exponent, 4)}`} />
      <DetailRow mono label="Tooltip body / arrow" detail={`${formatValue(surfaceContract?.tooltip?.body_radius)} / ${formatValue(surfaceContract?.tooltip?.arrow_height)} px`} />
      <DetailRow mono label="Tooltip half / shoulder" detail={`${formatValue(surfaceContract?.tooltip?.arrow_half)} / ${formatValue(surfaceContract?.tooltip?.shoulder)} px`} />
      <DetailRow mono label="Tooltip tip / inset / feather" detail={`${formatValue(surfaceContract?.tooltip?.tip_radius)} / ${formatValue(surfaceContract?.tooltip?.inset)} / ${formatValue(surfaceContract?.tooltip?.feather)} px`} />
      <DetailRow mono label="Settings surface" detail={`${settingsContract.width} × ${settingsContract.height} · r ${formatValue(settingsContract.radius)} · k ${formatValue(settingsContract.cubic_k, 4)}`} />
    </section>
    <p class="group-footnote">Normalized values every renderer consumes — Cairo, the dock frontend, and Better Blur's SDF.</p>
  </div>

</div>

<style>
  .action-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    padding: 10px;
  }
  .push-button {
    height: 24px;
    min-width: 0;
    padding: 0 8px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    border: 0;
    border-radius: var(--control-radius);
    color: var(--ink-hi);
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
    font-size: 12px;
    font-weight: 510;
    cursor: default;
    /* same fade as the pop-up button (tailwind duration-200 ease-out) */
    transition: all 200ms cubic-bezier(0, 0, 0.2, 1);
  }
  .push-button:hover { background: rgba(255, 255, 255, 0.13); }
  .push-button:active { background: rgba(255, 255, 255, 0.17); }
</style>
