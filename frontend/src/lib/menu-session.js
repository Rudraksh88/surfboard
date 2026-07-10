// Identity and current-state helpers for the one-shot native menu process.
// Tokens bind every helper result to the exact frontend menu that spawned it;
// group resolution keeps dispatch current without retargeting across app ids.

const fallbackSessionId = () =>
  `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;

export function createMenuTokenSource({ sessionId } = {}) {
  const session = sessionId || globalThis.crypto?.randomUUID?.() || fallbackSessionId();
  let sequence = 0;
  return () => `${session}:${++sequence}`;
}

export function isCurrentMenuResult(menu, token) {
  return typeof token === 'string' && token.length > 0 && menu?.token === token;
}

export function resolveCurrentMenuGroup(menu, tiles, keyOf) {
  if (!menu?.g || menu.key == null || !Array.isArray(tiles)) return null;
  const current = tiles.find((tile) => keyOf(tile) === menu.key);
  if (!current || current.app_id !== menu.g.app_id) return null;
  return current;
}

export function resolveOriginalWindow(menu, currentGroup) {
  const snapshotWindows = menu?.g?.windows;
  if (!Array.isArray(snapshotWindows) || snapshotWindows.length !== 1) return null;
  return resolveOriginalWindows(menu, currentGroup)[0] ?? null;
}

export function resolveOriginalWindows(menu, currentGroup) {
  const snapshotWindows = menu?.g?.windows;
  if (!Array.isArray(snapshotWindows) || !Array.isArray(currentGroup?.windows)) return [];
  const originalUuids = new Set(snapshotWindows.map((window) => window.uuid));
  return currentGroup.windows.filter((window) => originalUuids.has(window.uuid));
}
