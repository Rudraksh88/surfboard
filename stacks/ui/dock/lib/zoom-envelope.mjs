// Hover magnification: per-icon zoom factor, and the row-width envelope the native
// plate and the input region track.
//
// An icon's scale is 1 + bump * zoom factor, so the row's magnified width is its
// resting width plus `base * bump * (sum of the zoom factors)` — the "zoom mass".
//
// The obvious zoom factor is the falloff kernel sampled at the icon's centre, and
// that is what this dock used to do. It ripples. The kernel is sampled at the icon
// lattice (pitch = base + gap), and with the default radius only ~3 icons sit inside
// it, so sliding the cursor makes icons enter and leave the kernel and the sum
// wobbles: ~10px peak-to-peak at icon 58 / gap 16 / zoom 2.1, reversing four times
// per pitch. Nothing about the row changed, so it read as the plate pumping (the sum
// is the plate's width) and the icons jittering (every icon's position is a partial
// sum of it) — ZPR-29.
//
// The fix is to stop point-sampling: an icon's zoom factor here is the kernel
// AVERAGED over the icon's pitch-wide cell (`cellZoomFalloff`). Cells tile the row,
// so every partial sum telescopes into one integral over a contiguous span —
// `continuousZoomMass` — which is shift-invariant. Consequences, all exact:
//
//   * icon positions and the plate width are smooth in the cursor: no ripple left,
//   * sum of magnified widths + gaps == resting width + base*bump*mass, so the plate
//     is exactly the icons plus their side padding at every cursor position,
//   * gaps stay rigid and icon sizes keep the tuned parabola shape (the cell average
//     is renormalized so an icon under the cursor still reaches max_zoom exactly),
//   * separators split the row into runs, each integrated on its own, so their gap
//     stays real.
const finite = (value) => (Number.isFinite(value) ? value : 0);

// f(d) = 1 - d^2 on |d| < 1, 0 beyond: the falloff kernel, point-sampled.
export const zoomFalloff = (d) => {
  const t = Math.abs(finite(d));
  return t < 1 ? 1 - t * t : 0;
};

// Antiderivative of the kernel, for the integrated forms.
const kernelIntegral = (t) => t - (t * t * t) / 3;

// ∫ f((u - cursor) / radius) du over [from, to], clipped to the kernel's support.
const spanIntegral = (from, to, cursor, radius) => {
  const lo = Math.max(from, cursor - radius);
  const hi = Math.min(to, cursor + radius);
  if (hi <= lo) return 0;
  return radius * (kernelIntegral((hi - cursor) / radius) - kernelIntegral((lo - cursor) / radius));
};

// The kernel's average over a cell-wide window, normalized so a cell centred on the
// cursor still reads 1 (i.e. max_zoom stays max_zoom). This is the per-icon zoom
// factor; averaging over the cell is what makes the row's partial sums integrals.
export function cellZoomFalloff(distance, radius, cell) {
  if (!(radius > 0)) return 0;
  const half = Math.max(0, finite(cell)) / 2;
  if (half <= 0) return zoomFalloff(finite(distance) / radius);
  const peak = spanIntegral(-half, half, 0, radius);
  if (peak <= 0) return 0;
  const d = Math.abs(finite(distance));
  return spanIntegral(d - half, d + half, 0, radius) / peak;
}

// Normalizing constant of the above, in "mass per unit length" terms: the factor
// that turns a raw kernel integral into a sum of cell-averaged zoom factors.
const cellNorm = (radius, pitch) => spanIntegral(-pitch / 2, pitch / 2, 0, radius) / pitch;

// Sum of the icons' own zoom factors — the row's real magnification mass. With the
// cell-averaged kernel this equals continuousZoomMass exactly (up to the run cap);
// pass the point-sampled kernel to see the ripple the cell average removes.
export function discreteZoomMass(centers, zoomable, cursor, radius, pitch = 0) {
  if (!(radius > 0)) return 0;
  let mass = 0;
  for (let i = 0; i < centers.length; i++) {
    if (zoomable[i] === false) continue;
    const d = finite(cursor) - finite(centers[i]);
    mass += pitch > 0 ? cellZoomFalloff(d, radius, pitch) : zoomFalloff(d / radius);
  }
  return mass;
}

// Upper bound on the zoom mass over every cursor position: the sum of the icons'
// cell-averaged factors is a clipped kernel integral over the run divided by the
// cell norm, so it can never exceed the FULL kernel integral over that norm — and
// each factor is <= 1, so it can never exceed the icon count either. This is what
// auto-fit sizes the row against: resting width + base * bump * maxZoomMass is the
// widest the row can ever get, at any cursor position.
export function maxZoomMass(radius, pitch, iconCount = Infinity) {
  if (!(radius > 0) || !(pitch > 0)) return 0;
  const norm = spanIntegral(-pitch / 2, pitch / 2, 0, radius);
  if (norm <= 0) return 0;
  const full = spanIntegral(-radius, radius, 0, radius); // (4/3) * radius
  const count = Number.isFinite(iconCount) ? Math.max(0, iconCount) : Infinity;
  return Math.min(count, full / norm);
}

// Slot spans (row coords) of each run of adjacent zoomable icons: every icon owns a
// pitch-wide cell centred on its resting centre, so a run reaches half a pitch past
// its outer icons. Separators (zoomable === false) split runs. `count` is the run's
// icon count, the ceiling on the mass it can contribute.
export function zoomRuns(centers, zoomable, pitch) {
  const half = Math.max(0, finite(pitch)) / 2;
  const runs = [];
  let first = -1;
  for (let i = 0; i <= centers.length; i++) {
    const inRun = i < centers.length && zoomable[i] !== false;
    if (inRun && first < 0) first = i;
    if (!inRun && first >= 0) {
      runs.push({
        lo: finite(centers[first]) - half,
        hi: finite(centers[i - 1]) + half,
        count: i - first,
      });
      first = -1;
    }
  }
  return runs;
}

// The row's zoom mass: the kernel integrated over each run's cells. Because the cells
// tile the run, this is the exact sum of the icons' cell-averaged zoom factors — same
// number, no lattice sampling.
//
// A run shorter than the kernel is where the model is weakest: a run of k icons can
// never carry more than k (each factor is <= 1), so cap it there — that keeps short
// docks inside the plate's side-padding budget.
//
// `upTo` (row coords) integrates only the part of the row left of that point, which
// is what positions need: material at rest coordinate u is pushed right by the mass
// accumulated to its left. The cap is applied as a per-run factor so a partial mass
// and the run's full mass stay consistent.
export function continuousZoomMass(runs, cursor, radius, pitch, upTo = Infinity) {
  if (!(radius > 0) || !(pitch > 0)) return 0;
  const norm = cellNorm(radius, pitch) * pitch;
  if (norm <= 0) return 0;
  const c = finite(cursor);
  let mass = 0;
  for (const run of runs) {
    const full = spanIntegral(run.lo, run.hi, c, radius) / norm;
    if (full <= 0) continue;
    const factor = run.count > 0 && full > run.count ? run.count / full : 1;
    mass += factor * (upTo >= run.hi ? full : spanIntegral(run.lo, upTo, c, radius) / norm);
  }
  return mass;
}
