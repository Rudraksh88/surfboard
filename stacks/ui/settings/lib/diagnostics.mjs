// The Advanced page's status rows and Copy Diagnostics. The QML page shows
// plain status (user, 2026-11-03: no shape numbers or internal wording); the
// copied diagnostics keep every raw value, as AdvancedSection.svelte wrote
// them.

// A host channel ({state, detail}) as a status light and its label. Errors
// keep the host's message: that is the useful part.
function channelRow(label, hint, channel) {
  const state = channel ? channel.state : null;
  if (state === 'ready') return { label, hint, detail: 'Working', status: 'ok' };
  if (state === 'error') return { label, hint: channel.detail || hint, detail: 'Not working', status: 'error' };
  return { label, hint, detail: 'Checking…', status: 'wait' };
}

export function statusRows(runtime) {
  const status = runtime || {};
  return [
    channelRow('Blur preview', 'Blur follows your edits as you make them', status.live_preview),
    channelRow('Blur saved to KWin', 'KWin keeps these blur settings after a restart', status.durable_sync),
    {
      label: 'Window preview helper',
      hint: 'Draws the window thumbnails above the dock',
      detail: status.thumbnail_renderer ? 'Installed' : 'Missing',
      status: status.thumbnail_renderer ? 'ok' : 'wait',
    },
  ];
}

/// The settings surface as the page measured it: the host's contract with
/// the window's own size.
export function settingsContract(snapshot, width, height) {
  const contract = snapshot && snapshot.surface_contract ? snapshot.surface_contract.settings : null;
  return Object.assign({}, contract || {}, { width, height });
}

/// The clipboard text, key for key as the page wrote it.
export function diagnosticsText(snapshot, runtime, contract, generatedAt) {
  const config = (snapshot && snapshot.config) || {};
  const surface = Object.assign({}, (snapshot && snapshot.surface_contract) || {}, { settings: contract });
  return JSON.stringify({
    generated_at: generatedAt,
    revision: (snapshot && snapshot.revision) || 0,
    runtime,
    surface_contract: surface,
    dock_mode: config.dock_mode,
    layout: config.layout,
    behavior: config.behavior,
    window_previews: config.window_previews,
    menus: config.menus,
    recent_files: config.recent_files,
  }, null, 2);
}
