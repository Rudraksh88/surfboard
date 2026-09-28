// Dock tooltips show only where nothing covers the tooltip band above the icons.
// An open stack reports the one span it occupies there. An open context menu
// reports one span per menu surface reaching the band (root and open submenus)
// and covers the whole band until its first report. Spans are [left, right] in
// screen-centre px.

export const WHOLE_BAND = Object.freeze([-Infinity, Infinity]);

// True when a tooltip centred at `cx` with width `w` comes within `gap` px of
// `span`. Anything but a two-element span covers nothing.
export function tooltipOverlapsSpan(cx, w, span, gap = 8) {
  if (!Array.isArray(span) || span.length !== 2) return false;
  return cx + w / 2 + gap > span[0] && cx - w / 2 - gap < span[1];
}

export function tooltipObstructed(cx, w, spans, gap = 8) {
  return Array.isArray(spans) && spans.some((span) => tooltipOverlapsSpan(cx, w, span, gap));
}

// The spans of a menu helper report, or null when it is malformed.
export function parseMenuZone(zone) {
  if (!Array.isArray(zone)) return null;
  const spans = [];
  for (const span of zone) {
    if (!Array.isArray(span) || span.length !== 2) return null;
    const [left, right] = span;
    if (!Number.isFinite(left) || !Number.isFinite(right) || left > right) return null;
    spans.push([left, right]);
  }
  return spans;
}
