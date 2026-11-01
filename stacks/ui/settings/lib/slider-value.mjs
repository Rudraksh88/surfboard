// SliderRow's number handling (frontend SliderRow.svelte): the value field
// shows the step's decimals, typed values clamp into the current range, and a
// range that collapses (Indicator offset's max tracks Bottom padding) disables
// the row instead of painting a NaN fill.

export function precision(step) {
  const decimals = String(step).split('.')[1];
  return decimals ? decimals.length : 0;
}

export function collapsed(min, max) {
  return !(max - min > 0);
}

// A typed or stepped value clamped into [min, max]; null when not a number.
export function bounded(raw, min, max) {
  const numeric = Number(raw);
  if (!Number.isFinite(numeric)) return null;
  return Math.max(min, Math.min(max, numeric));
}

// The canonical value as the slider shows it: clamped into the current range,
// which can move while the value stands still.
export function shown(value, min, max) {
  const canonical = Number(value);
  if (!Number.isFinite(canonical)) return null;
  return Math.max(min, Math.min(collapsed(min, max) ? min : max, canonical));
}

// Fill along the track, 0..1.
export function fill(value, min, max) {
  if (collapsed(min, max)) return 0;
  return Math.max(0, Math.min(1, (value - min) / (max - min)));
}

export function format(value, step) {
  return Number(value).toFixed(precision(step));
}

// A pointer x along the track (WebKit's range input: the knob's centre runs
// from half a knob in from each end) as a value snapped to the step.
export function valueAt(x, width, knob, min, max, step) {
  const travel = width - knob;
  const t = travel > 0 ? Math.max(0, Math.min(1, (x - knob / 2) / travel)) : 0;
  const raw = min + t * (max - min);
  const snapped = min + Math.round((raw - min) / step) * step;
  return Number(Math.max(min, Math.min(max, snapped)).toFixed(precision(step) + 2));
}
