// The Settings window's squircle (docs/squircle-surfaces.md): the dock
// plate's canonical corner, a cubic Bezier whose handles reach `k` of the
// radius along each side (k 0.5523 is a circle, the plate's default 0.8 its
// squircle), joined by straight edges. Better Blur RX masks the window's blur
// with the superellipse that matches the plate's k, so Settings takes the
// plate's k and the two stay one shape.

export const CIRCLE_K = 0.5522847498;

// One corner's radius, clamped to half the box as the plate clamps it.
function clampRadius(radius, width, height) {
  return Math.max(0, Math.min(radius, width / 2, height / 2));
}

const fmt = (v) => Number(v.toFixed(3));

// An SVG path of the `width` x `height` box `inset` in on every side, its
// corners rounded by `radii` ({ tl, tr, br, bl }, each 0 for a square one).
// A stroke of width s drawn on the path at inset s / 2 lies wholly inside.
export function squirclePath(width, height, radii, k, inset = 0) {
  const left = inset;
  const top = inset;
  const right = Math.max(left, width - inset);
  const bottom = Math.max(top, height - inset);
  const w = right - left;
  const h = bottom - top;
  const r = (v) => clampRadius(Math.max(0, (v || 0) - inset), w, h);
  const tl = r(radii.tl), tr = r(radii.tr), br = r(radii.br), bl = r(radii.bl);
  const parts = [`M ${fmt(left + tl)} ${fmt(top)}`, `L ${fmt(right - tr)} ${fmt(top)}`];
  if (tr > 0) parts.push(`C ${fmt(right - tr + k * tr)} ${fmt(top)} ${fmt(right)} ${fmt(top + tr - k * tr)} ${fmt(right)} ${fmt(top + tr)}`);
  parts.push(`L ${fmt(right)} ${fmt(bottom - br)}`);
  if (br > 0) parts.push(`C ${fmt(right)} ${fmt(bottom - br + k * br)} ${fmt(right - br + k * br)} ${fmt(bottom)} ${fmt(right - br)} ${fmt(bottom)}`);
  parts.push(`L ${fmt(left + bl)} ${fmt(bottom)}`);
  if (bl > 0) parts.push(`C ${fmt(left + bl - k * bl)} ${fmt(bottom)} ${fmt(left)} ${fmt(bottom - bl + k * bl)} ${fmt(left)} ${fmt(bottom - bl)}`);
  parts.push(`L ${fmt(left)} ${fmt(top + tl)}`);
  if (tl > 0) parts.push(`C ${fmt(left)} ${fmt(top + tl - k * tl)} ${fmt(left + tl - k * tl)} ${fmt(top)} ${fmt(left + tl)} ${fmt(top)}`);
  parts.push('Z');
  return parts.join(' ');
}

// The top-left corner's input rows, as the plate scans its region: per pixel
// row y in [0, radius), the inside starts at the curve's x at the row's middle
// (rounded inward) and runs to `radius`, where the window's straight bands
// take over. Rows with the same start merge: [{ x, y, width, height }].
// The other corners mirror it.
export function cornerSpans(radius, k) {
  const r = Math.max(0, Math.floor(radius));
  if (r === 0) return [];
  // The corner from (0, r) to (r, 0): controls (0, r - k r), (r - k r, 0).
  const h = k * r;
  const at = (t) => {
    const u = 1 - t;
    const x = 3 * u * u * t * 0 + 3 * u * t * t * (r - h) + t * t * t * r;
    const y = u * u * u * r + 3 * u * u * t * (r - h);
    return [x, y];
  };
  // y falls monotonically along the curve: bisect for the row's middle.
  const xAtY = (yMid) => {
    let lo = 0, hi = 1;
    for (let i = 0; i < 40; i++) {
      const mid = (lo + hi) / 2;
      if (at(mid)[1] > yMid) lo = mid;
      else hi = mid;
    }
    return at((lo + hi) / 2)[0];
  };
  const spans = [];
  for (let y = 0; y < r; y++) {
    const x = Math.min(r, Math.ceil(xAtY(y + 0.5) - 1e-9));
    if (x >= r) continue;
    const last = spans[spans.length - 1];
    if (last && last.x === x && last.y + last.height === y) last.height += 1;
    else spans.push({ x, y, width: r - x, height: 1 });
  }
  return spans;
}
