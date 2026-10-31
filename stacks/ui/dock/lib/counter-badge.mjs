// null hides the whole badge; an empty string keeps its fill and outline.
// Older snapshots retain the original enabled + count behavior.
export function counterBadgeLabel(windowCount, settings = {}) {
  if (settings.enabled === false || windowCount <= 1) return null;
  if (settings.label === 'none') return '';
  if (settings.label === 'asterisk') return '*';
  return String(windowCount);
}
