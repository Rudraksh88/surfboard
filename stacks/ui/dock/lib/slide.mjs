// The visibility slide's curve and clock (docs/qml-dock-parity.md section 17a),
// App.svelte's code as written: one eased progress moves the row and is
// streamed to the plate, 0 = hidden rest, 1 = shown rest.

export const VISIBILITY_EDGE_GAP = 12;
// The plate is a separate pipeline (bridge -> pipe -> its main loop): it gets
// the curve this far ahead so both surfaces present the same value.
export const PLATE_LEAD_MS = 16;

// cubic-bezier(0.4, 0, 0.2, 1) — the curve the CSS transition used. Newton
// iteration on the x polynomial; plenty of precision for slide progress.
export function cubicBezierEase(x1, y1, x2, y2) {
  const cx = 3 * x1;
  const bx = 3 * (x2 - x1) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * y1;
  const by = 3 * (y2 - y1) - cy;
  const ay = 1 - cy - by;
  const sampleX = (t) => ((ax * t + bx) * t + cx) * t;
  const sampleY = (t) => ((ay * t + by) * t + cy) * t;
  const sampleDx = (t) => (3 * ax * t + 2 * bx) * t + cx;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let t = x;
    for (let i = 0; i < 5; i++) {
      const err = sampleX(t) - x;
      if (Math.abs(err) < 1e-5) break;
      const dx = sampleDx(t);
      if (Math.abs(dx) < 1e-6) break;
      t -= err / dx;
    }
    return sampleY(Math.min(1, Math.max(0, t)));
  };
}
export const SLIDE_EASE = cubicBezierEase(0.4, 0, 0.2, 1);

export function slideDurationMs(animationMs) {
  return Math.max(0, Math.trunc(Number(animationMs) || 0));
}

// A ramp's duration: constant speed on retargets, so a reversal from 40%
// travel gets 40% of the configured duration.
export function rampDurationMs(animationMs, from, target) {
  return slideDurationMs(animationMs) * Math.abs(target - from);
}

// Progress `elapsed` ms into a ramp from `from` to `target` lasting `duration`.
export function slideEaseAt(from, target, duration, elapsed) {
  if (duration <= 0) return target;
  const t = Math.min(1, Math.max(0, elapsed / duration));
  return from + (target - from) * SLIDE_EASE(t);
}

// How far below its rest the row sits at `progress` of a ramp measured over
// `travel` px: the page's inline translate3d, two decimals, none when shown.
export function slideOffset(progress, travel) {
  if (progress >= 1) return 0;
  return Number(((1 - progress) * travel).toFixed(2));
}

// A bouncing tile's extra track below the edge during a ramp (parity 10a,
// reworked): linear in the slide's progress, from `trackFrom` where the ramp
// started (progress `from`) to `trackEnd` at its target. The page scaled a
// clearance at the live zoom by (1 − p): with the zoom arming under the
// pointer the clearance tripled mid-reveal, and the icon dropped while the
// row rose, then rushed up. Mapped this way the track is continuous across
// retargets and moves at a constant ratio of the row's speed. Two decimals,
// none under 0.005.
export function trackOffset(progress, from, target, trackFrom, trackEnd) {
  const span = from - target;
  const share = Math.abs(span) < 1e-9 ? 0 : Math.min(1, Math.max(0, (progress - target) / span));
  const value = trackEnd + (trackFrom - trackEnd) * share;
  return value > 0.005 ? Number(value.toFixed(2)) : 0;
}
