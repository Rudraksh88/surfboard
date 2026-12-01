// null hides the whole badge; an empty string keeps its fill and outline.
// Older snapshots retain the original enabled + count behavior.
export function counterBadgeLabel(windowCount, settings = {}) {
  if (settings.enabled === false || windowCount <= 1) return null;
  if (settings.label === 'none') return '';
  if (settings.label === 'asterisk') return '*';
  return String(windowCount);
}

// The badge's two drop shadows, black, as DockTile draws them
// (RectangularShadow): px down, blur in px, alpha.
export const BADGE_SHADOWS = Object.freeze([
  Object.freeze({ offsetY: 1, blur: 3, alpha: 0.45 }),
  Object.freeze({ offsetY: 0, blur: 1, alpha: 0.35 }),
]);

// How far past the pill the shadows paint, in the badge's own px: a
// RectangularShadow reaches its blur past its box, moved by its offset; one
// px more for the antialiased edge.
export function badgeShadowReach(shadows = BADGE_SHADOWS) {
  let reach = 0;
  for (const shadow of shadows) reach = Math.max(reach, shadow.blur + Math.abs(shadow.offsetY));
  return reach + 1;
}

// The icon glass's hole for a badge (docs/dock-icon-glass.md): the shadows'
// footprint, the mapped pill grown by their reach with its corners rounded
// by `radius`, out to whole logical px, as a Wayland region holds integers.
// The corner a px tighter than the footprint's (a smaller corner cuts less),
// so every pixel the shadows touch is inside and none reads as glass; and
// rounded, not the bounding box, so the icon's own edges round the badge
// keep theirs. null for no rect or an empty one.
export function badgeHoleRect(rect, radius = 0) {
  if (!rect || !(rect.width > 0) || !(rect.height > 0)) return null;
  const x = Math.floor(rect.x);
  const y = Math.floor(rect.y);
  return {
    x, y,
    width: Math.ceil(rect.x + rect.width) - x,
    height: Math.ceil(rect.y + rect.height) - y,
    radius: radius > 1 ? Math.floor(radius) - 1 : 0,
  };
}
