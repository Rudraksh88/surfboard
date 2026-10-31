import {
  isCurrentMenuResult,
  resolveCurrentMenuGroup,
  resolveOriginalWindows,
} from './menu-session.mjs';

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

// The popup body remains centred on the tile's stable rest position while the
// pointer follows the icon's live magnified centre. Keeping these two protocol
// fields distinct prevents an unclamped popup from chasing zoom just to move
// its arrow.
export function thumbnailAnchors(restOffsetX, visualOffsetX) {
  const offsetX = Number.isFinite(restOffsetX) ? restOffsetX : 0;
  return {
    offsetX,
    arrowOffsetX: Number.isFinite(visualOffsetX) ? visualOffsetX : offsetX,
  };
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
