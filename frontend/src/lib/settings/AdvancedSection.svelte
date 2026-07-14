<script>
  let { snapshot, runtimeStatus, settingsContract, onresync, onreload, oninspector } = $props();

  let copyState = $state('idle');
  let copyReset = 0;

  const config = $derived(snapshot.config);
  const revision = $derived(snapshot.revision ?? 0);
  const surfaceContract = $derived(snapshot.surface_contract);
  const compositorReady = $derived(
    runtimeStatus?.live_preview?.state === 'ready' &&
      runtimeStatus?.durable_sync?.state === 'ready',
  );

  $effect(() => () => clearTimeout(copyReset));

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
      <button class="reset-button sync-button" onclick={onresync} title="Re-synchronize Better Blur">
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
        <button class="primary-action" onclick={onresync}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M4.2 5.2A6 6 0 1 1 3 9m1.2-3.8V2.8m0 2.4h2.4"></path></svg><span><strong>Re-synchronize</strong><small>Preview + durable contract</small></span></button>
        <button onclick={onreload}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M9 3v6l4 2M4 5.5A6 6 0 1 0 6 3.8"></path></svg><span><strong>Reload dock UI</strong><small>Keep the native host running</small></span></button>
        <button onclick={oninspector}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M3 4h12v9H3V4Zm3 11h6M9 13v2"></path></svg><span><strong>Dock Web Inspector</strong><small>Includes __magProfile()</small></span></button>
        <button onclick={copyDiagnostics}><svg viewBox="0 0 18 18" aria-hidden="true"><path d="M6 5V3h8v10h-2M4 5h8v10H4V5Z"></path></svg><span><strong>{copyState === 'copied' ? 'Copied' : copyState === 'failed' ? 'Copy failed' : 'Copy diagnostics'}</strong><small>Runtime + canonical state</small></span></button>
      </div>
    </div>
  </aside>
</div>
