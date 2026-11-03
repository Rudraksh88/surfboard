// Keyboard handling for the Settings window (docs/qml-dock-port.md, slice 7
// keyboard pass): the section column scrolls by WebKit's key steps, a control
// that takes keyboard focus is scrolled clear of the edge fades, range inputs
// step as WebKit's do, and menus and the sidebar move a highlight. Keys arrive
// as action names (KeyFocus.action).

import { precision } from './slider-value.mjs';

// WebKit's arrow-key scroll step, and the share of the view a page moves.
export const LINE_PX = 40;
export const PAGE_FRACTION = 0.875;

// The scroll position after a key, from `from` (the running scroll's goal);
// null when the key does not scroll. Space pages down, Shift+Space up.
export function scrollTarget(action, from, viewHeight, max) {
  const page = Math.max(LINE_PX, viewHeight * PAGE_FRACTION);
  let next;
  switch (action) {
    case 'up': next = from - LINE_PX; break;
    case 'down': next = from + LINE_PX; break;
    case 'pageup': case 'shiftspace': next = from - page; break;
    case 'pagedown': case 'space': next = from + page; break;
    case 'home': next = 0; break;
    case 'end': next = max; break;
    default: return null;
  }
  return Math.max(0, Math.min(max, next));
}

// The scroll position that shows content px [top, bottom] at least `margin`
// inside each edge, moving as little as it can; a box taller than the room
// shows its top. Within a margin of either end it goes to the end, where that
// edge has no fade. null when it already shows.
export function revealTarget(top, bottom, scrollTop, viewHeight, max, margin) {
  let next;
  if (top - margin < scrollTop) next = top - margin;
  else if (bottom + margin > scrollTop + viewHeight) next = Math.min(bottom + margin - viewHeight, top - margin);
  else return null;
  if (next < margin) next = 0;
  else if (next > max - margin) next = max;
  next = Math.max(0, Math.min(max, next));
  return Math.abs(next - scrollTop) < 0.5 ? null : next;
}

// A range input's key, as WebKit steps one: arrows move a step, Page Up/Down
// a tenth of the range (at least a step), Home/End go to the ends. The value
// snaps to the step counted from min and stays on it inside the range (a max
// off the step yields the last step below it); null when the key does not
// apply or the range is empty.
export function rangeKey(action, value, min, max, step) {
  if (!(max > min) || !(step > 0)) return null;
  const page = Math.max(step, Math.round((max - min) / 10 / step) * step);
  let next;
  switch (action) {
    case 'up': case 'right': next = value + step; break;
    case 'down': case 'left': next = value - step; break;
    case 'pageup': next = value + page; break;
    case 'pagedown': next = value - page; break;
    case 'home': next = min; break;
    case 'end': next = max; break;
    default: return null;
  }
  const top = min + Math.floor((max - min) / step + 1e-9) * step;
  const snapped = min + Math.round((next - min) / step) * step;
  return Number(Math.max(min, Math.min(top, snapped)).toFixed(precision(step) + 2));
}

// A list highlight after a key (a menu, the sidebar): Up/Down move one and
// stop at the ends, Home/End jump; from nothing (-1), Down takes the first and
// Up the last. null for other keys or an empty list.
export function listStep(action, index, count) {
  if (count <= 0) return null;
  switch (action) {
    case 'home': return 0;
    case 'end': return count - 1;
    case 'up': return index < 0 ? count - 1 : Math.max(0, index - 1);
    case 'down': return index < 0 ? 0 : Math.min(count - 1, index + 1);
    default: return null;
  }
}

// Type-select in a menu (macOS): the first label starting with the typed
// prefix, ignoring case, searched from the highlight onwards and wrapping. A
// prefix of one letter (or that letter repeated) moves past the highlight, so
// pressing it again cycles through the items that start with it. -1 when none
// matches.
export function typeSelect(labels, prefix, from) {
  const needle = prefix.toLowerCase();
  if (needle === '' || labels.length === 0) return -1;
  const repeated = needle.split('').every((c) => c === needle[0]);
  const target = repeated ? needle[0] : needle;
  const count = labels.length;
  const start = from < 0 ? 0 : from + (repeated ? 1 : 0);
  for (let i = 0; i < count; i++) {
    const index = (start + i) % count;
    if (String(labels[index]).toLowerCase().startsWith(target)) return index;
  }
  return -1;
}
