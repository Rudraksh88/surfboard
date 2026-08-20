// The second line of a preset row: when the file was last written, and which
// build wrote it. Provenance is what a preset row can usefully say — the name
// is already above it, and "Full dock settings" was true of every preset.

const DAY_MS = 24 * 60 * 60 * 1000;

function startOfDay(time) {
  const date = new Date(time);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/// "today" / "yesterday" / a weekday inside the last week / "3 Aug" / "3 Aug 2025".
export function savedWhen(savedMs, now = Date.now()) {
  if (!Number.isFinite(savedMs) || savedMs <= 0) return '';
  const days = Math.round((startOfDay(now) - startOfDay(savedMs)) / DAY_MS);
  // A file written moments ago can carry a clock skew into tomorrow; it is
  // still "today" to the person looking at it.
  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  const date = new Date(savedMs);
  if (days < 7) return date.toLocaleDateString(undefined, { weekday: 'long' });
  const sameYear = date.getFullYear() === new Date(now).getFullYear();
  return date.toLocaleDateString(undefined, {
    day: 'numeric',
    month: 'short',
    ...(sameYear ? {} : { year: 'numeric' }),
  });
}

/// The whole line. Either half may be missing (a hand-written file carries no
/// version; a filesystem may not report a time), and the separator goes with
/// whichever half is absent.
export function presetSubtitle(preset, now = Date.now()) {
  const when = savedWhen(preset?.saved_ms, now);
  const version = (preset?.version ?? '').trim();
  const parts = [];
  if (when) parts.push(`Saved ${when}`);
  if (version) parts.push(`v${version}`);
  return parts.join(' · ');
}
