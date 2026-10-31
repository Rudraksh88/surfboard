// One-shot Recent Files request gate. Native menus cannot be mutated after
// spawning, so App.svelte waits briefly before composing the spec. Session-
// scoped ids, app-id checks, cancellation, and a bounded timeout ensure a late
// backend reply can never open or alter the wrong menu.

const fallbackSessionId = () =>
  `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;

// `setTimer`/`clearTimer` default to the browser's; the QML dock, which has
// none, passes its own.
export function createRecentRequestGate(
  send,
  { timeoutMs = 120, sessionId, setTimer = setTimeout, clearTimer = clearTimeout } = {},
) {
  const session =
    sessionId || globalThis.crypto?.randomUUID?.() || fallbackSessionId();
  const pending = new Map();
  let sequence = 0;

  function finish(requestId, items) {
    const entry = pending.get(requestId);
    if (!entry) return false;
    pending.delete(requestId);
    clearTimer(entry.timer);
    entry.resolve(Array.isArray(items) ? items : []);
    return true;
  }

  function request(appId) {
    const requestId = `${session}:${++sequence}`;
    return new Promise((resolve) => {
      const timer = setTimer(() => finish(requestId, []), timeoutMs);
      pending.set(requestId, { appId, resolve, timer });
      send({ type: 'recentfiles', request_id: requestId, app_id: appId });
    });
  }

  function resolve(requestId, appId, items) {
    const entry = pending.get(requestId);
    if (!entry || entry.appId !== appId) return false;
    return finish(requestId, items);
  }

  function cancelAll() {
    for (const requestId of [...pending.keys()]) finish(requestId, []);
  }

  return { request, resolve, cancelAll };
}

export function recentsEnabledFor(config, appId) {
  const overrides = config?.app_overrides;
  if (overrides && Object.prototype.hasOwnProperty.call(overrides, appId)) {
    return Boolean(overrides[appId]);
  }
  return config?.enabled !== false;
}
