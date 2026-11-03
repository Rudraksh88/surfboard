// The second line of a preset row and the notice's split, ported from
// frontend/src/lib/preset-label.js and PresetsSection.svelte. Provenance is
// what a preset row can usefully say: when the file was last written, and
// which build wrote it.
import { dayMonth, dayMonthYear, weekday } from './dates.mjs';

const DAY_MS = 24 * 60 * 60 * 1000;

function startOfDay(time) {
  const date = new Date(time);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/// "today" / "yesterday" / a weekday inside the last week / "3 Aug" / "3 Aug 2025".
export function savedWhen(savedMs, now, words) {
  if (!Number.isFinite(savedMs) || savedMs <= 0) return '';
  const days = Math.round((startOfDay(now) - startOfDay(savedMs)) / DAY_MS);
  // A file written moments ago can carry a clock skew into tomorrow; it is
  // still "today" to the person looking at it.
  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  const date = new Date(savedMs);
  if (days < 7) return weekday(date, words);
  const sameYear = date.getFullYear() === new Date(now).getFullYear();
  return sameYear ? dayMonth(date, words) : dayMonthYear(date, words);
}

/// The whole line. Either half may be missing (a hand-written file carries no
/// version; a filesystem may not report a time), and the separator goes with
/// whichever half is absent.
export function presetSubtitle(preset, now, words) {
  const when = savedWhen(preset ? preset.saved_ms : undefined, now, words);
  const version = String((preset && preset.version) || '').trim();
  const parts = [];
  if (when) parts.push(`Saved ${when}`);
  if (version) parts.push(`v${version}`);
  return parts.join(' · ');
}

/// What a row says under the name: for the active preset whether it still
/// matches, for the others where they came from.
export function presetRowSubtitle(preset, active, changed, now, words) {
  if (active) return changed ? 'Active · modified' : 'Active';
  return presetSubtitle(preset, now, words);
}

/// Middle elision for the notice line: a head that shrinks and a tail that
/// never does. The tail is the file name, separator included, so a cut line
/// reads ".../<name>".
export function noticeParts(text) {
  const line = text || '';
  const cut = line.lastIndexOf('/');
  return cut < 0
    ? { head: line, tail: '' }
    : { head: line.slice(0, cut), tail: line.slice(cut) };
}

/// The preset names in list order: the rows are made again only when these
/// change (an echo of the same list keeps them, hover included). A list that
/// went through a QML var property can come back array-like, not an Array.
export function presetNames(presets) {
  const names = [];
  const length = presets && typeof presets.length === 'number' ? presets.length : 0;
  for (let index = 0; index < length; index += 1) names.push(String(presets[index].name));
  return names;
}

/// Text for a Qt rich-text run: the presets folder goes inside the footnote.
export function escapeHtml(text) {
  return String(text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}
