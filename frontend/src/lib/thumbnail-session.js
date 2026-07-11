import {
  isCurrentMenuResult,
  resolveCurrentMenuGroup,
  resolveOriginalWindows,
} from './menu-session.js';

export function isThumbnailEligible(
  group,
  { available = true, singleWindow = false, isSeparator = () => false } = {},
) {
  if (!available || !group || isSeparator(group)) return false;
  return (group.windows?.length ?? 0) >= (singleWindow ? 1 : 2);
}

export function buildThumbnailWindows(group) {
  return group.windows.map((window) => ({
    uuid: window.uuid,
    title: window.title || group.name,
    minimized: Boolean(window.minimized),
    active: Boolean(window.active),
  }));
}

export function thumbnailSpecKey(spec) {
  return JSON.stringify(spec);
}

export function resolveThumbnailPick(session, token, id, tiles, keyOf) {
  if (!isCurrentMenuResult(session, token) || typeof id !== 'string') return null;
  const group = resolveCurrentMenuGroup(session, tiles, keyOf);
  const windows = resolveOriginalWindows(session, group);
  if (id.startsWith('activate:')) {
    const uuid = id.slice('activate:'.length);
    return windows.some((window) => window.uuid === uuid) ? { type: 'activate', uuid } : null;
  }
  if (id.startsWith('close:')) {
    const uuid = id.slice('close:'.length);
    const window = windows.find((candidate) => candidate.uuid === uuid);
    return window && window.closeable !== false ? { type: 'close', uuid } : null;
  }
  return null;
}
