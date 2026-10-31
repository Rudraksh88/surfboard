import assert from 'node:assert/strict';
import test from 'node:test';

import {
  cellZoomFalloff,
  continuousZoomMass,
  discreteZoomMass,
  maxZoomMass,
  zoomFalloff,
  zoomRuns,
} from './ui/dock/lib/zoom-envelope.mjs';

// The shipped default layout and the user-tuned one that exposed the ripple.
const LAYOUTS = {
  tuned: { base: 58, gap: 16, bump: 1.1, padX: 12, radius: 120 },
  design: { base: 50, gap: 20, bump: 0.8, padX: 16, radius: 120 },
};
const pitchOf = (l) => l.base + l.gap;

// Mirror of restRow() for icon/separator rows: 'i' = icon, 's' = separator.
function row(tiles, { base, gap }, sepW = 14) {
  const bw = tiles.map((t) => (t === 's' ? sepW : base));
  const total = bw.reduce((a, b) => a + b, 0) + Math.max(0, bw.length - 1) * gap;
  const centers = [];
  let x = -total / 2;
  for (let i = 0; i < bw.length; i++) {
    centers.push(x + bw[i] / 2);
    x += bw[i] + gap;
  }
  return { bw, centers, total, zoomable: tiles.map((t) => t !== 's') };
}

const icons = (n) => Array(n).fill('i');
const withSeparators = ['i', 'i', 'i', 'i', 's', 'i', 'i', 'i', 's', 'i', 'i'];

// Mirror of App.svelte's hover layout: cell-averaged scales, rigid gaps, row centred
// on its magnified total. Returns per-tile widths and translations.
function magnified(r, cursor, l) {
  const scales = r.centers.map((rc, i) =>
    r.zoomable[i] ? 1 + l.bump * cellZoomFalloff(cursor - rc, l.radius, pitchOf(l)) : 1,
  );
  const widths = scales.map((s, i) => r.bw[i] * s);
  const total = widths.reduce((a, b) => a + b, 0) + Math.max(0, widths.length - 1) * l.gap;
  const tx = [];
  let x = -total / 2;
  for (let i = 0; i < widths.length; i++) {
    tx.push(x + widths[i] / 2 - r.centers[i]);
    x += widths[i] + l.gap;
  }
  return { scales, widths, total, tx };
}

const envelopeOf = (r, cursor, l) =>
  r.total +
  l.base *
    l.bump *
    continuousZoomMass(zoomRuns(r.centers, r.zoomable, pitchOf(l)), cursor, l.radius, pitchOf(l));

// Cursor positions the pointer can actually reach: the plate it is inside of.
function sweep(r, l, step = 0.25) {
  const half = r.total / 2 + l.padX;
  const cursors = [];
  for (let c = -half; c <= half; c += step) cursors.push(c);
  return cursors;
}

// Extremum-to-extremum swings that happen within less than one tile pitch of cursor
// travel: real magnification moves icons over hundreds of px per pitch at most once,
// so anything oscillating faster than the pitch is lattice sampling noise.
function subPitchWobble(values, cursors, pitch) {
  const extrema = [];
  for (let k = 1; k < values.length - 1; k++) {
    const before = values[k] - values[k - 1];
    const after = values[k + 1] - values[k];
    if ((before > 0 && after < 0) || (before < 0 && after > 0)) extrema.push([cursors[k], values[k]]);
  }
  let worst = 0;
  for (let k = 1; k < extrema.length; k++) {
    if (Math.abs(extrema[k][0] - extrema[k - 1][0]) < pitch) {
      worst = Math.max(worst, Math.abs(extrema[k][1] - extrema[k - 1][1]));
    }
  }
  return worst;
}

test('the point-sampled kernel is the truncated parabola, symmetric and clamped', () => {
  assert.equal(zoomFalloff(0), 1);
  assert.equal(zoomFalloff(0.5), 0.75);
  assert.equal(zoomFalloff(-0.5), 0.75);
  assert.equal(zoomFalloff(1), 0);
  assert.equal(zoomFalloff(4), 0);
  assert.equal(zoomFalloff(undefined), 1); // non-finite reads as "under the cursor"
});

test('the cell average peaks at 1, is symmetric, and dies past radius + half a cell', () => {
  const { radius } = LAYOUTS.tuned;
  const pitch = pitchOf(LAYOUTS.tuned);
  assert.equal(cellZoomFalloff(0, radius, pitch), 1); // max_zoom stays max_zoom
  assert.equal(
    cellZoomFalloff(30, radius, pitch).toFixed(12),
    cellZoomFalloff(-30, radius, pitch).toFixed(12),
  );
  assert.equal(cellZoomFalloff(radius + pitch / 2, radius, pitch), 0);
  assert.equal(cellZoomFalloff(10 * radius, radius, pitch), 0);
  // Monotone decreasing, and gentler than the point kernel near the peak.
  let previous = Infinity;
  for (let d = 0; d <= radius + pitch; d += 1) {
    const value = cellZoomFalloff(d, radius, pitch);
    assert.ok(value <= previous + 1e-12, `not monotone at ${d}`);
    previous = value;
  }
  assert.ok(cellZoomFalloff(20, radius, pitch) < zoomFalloff(20 / radius));
  assert.equal(cellZoomFalloff(0, 0, pitch), 0); // degenerate radius
});

test('a plain icon row is one run, extended half a pitch past the end icons', () => {
  const l = LAYOUTS.tuned;
  const r = row(icons(4), l);
  const pitch = pitchOf(l);
  assert.deepEqual(zoomRuns(r.centers, r.zoomable, pitch), [
    { lo: r.centers[0] - pitch / 2, hi: r.centers[3] + pitch / 2, count: 4 },
  ]);
});

test('separators split runs so the hole is not filled with zoom mass', () => {
  const l = LAYOUTS.tuned;
  const pitch = pitchOf(l);
  const r = row(['i', 'i', 's', 'i', 'i'], l);
  const runs = zoomRuns(r.centers, r.zoomable, pitch);
  assert.equal(runs.length, 2);
  assert.equal(runs[0].hi, r.centers[1] + pitch / 2);
  assert.equal(runs[1].lo, r.centers[3] - pitch / 2);
  // Same tiles with the separator swapped for an icon: one run, more mass at the gap.
  const solid = row(icons(5), l);
  const cursor = r.centers[2];
  assert.ok(
    continuousZoomMass(runs, cursor, l.radius, pitch) <
      continuousZoomMass(zoomRuns(solid.centers, solid.zoomable, pitch), cursor, l.radius, pitch),
  );
});

test('degenerate inputs yield no mass instead of NaN', () => {
  const runs = [{ lo: -100, hi: 100, count: 3 }];
  assert.equal(continuousZoomMass(runs, 0, 0, 74), 0);
  assert.equal(continuousZoomMass(runs, 0, 120, 0), 0);
  assert.equal(continuousZoomMass([], 0, 120, 74), 0);
  assert.equal(discreteZoomMass([], [], 0, 120), 0);
  assert.equal(discreteZoomMass([0], [true], 0, 0), 0);
  assert.deepEqual(zoomRuns([], [], 74), []);
});

test('the cell-averaged mass IS the row envelope — no lattice sum needed', () => {
  for (const [name, l] of Object.entries(LAYOUTS)) {
    for (const tiles of [icons(12), icons(3), withSeparators]) {
      const r = row(tiles, l);
      const runs = zoomRuns(r.centers, r.zoomable, pitchOf(l));
      for (const c of sweep(r, l, 1)) {
        const sum = discreteZoomMass(r.centers, r.zoomable, c, l.radius, pitchOf(l));
        const integrated = continuousZoomMass(runs, c, l.radius, pitchOf(l));
        assert.ok(
          Math.abs(sum - integrated) < 1e-9,
          `${name}/${tiles.join('')} @${c}: sum ${sum} vs integral ${integrated}`,
        );
      }
    }
  }
});

test('the plate width equals the icons plus their side padding, always', () => {
  for (const [name, l] of Object.entries(LAYOUTS)) {
    for (const tiles of [icons(12), icons(6), withSeparators]) {
      const r = row(tiles, l);
      for (const c of sweep(r, l, 1)) {
        const { total, widths, tx } = magnified(r, c, l);
        assert.ok(
          Math.abs(envelopeOf(r, c, l) - total) < 1e-9,
          `${name}/${tiles.join('')} @${c}: envelope ${envelopeOf(r, c, l)} vs row ${total}`,
        );
        // ... and the icons sit inside it, symmetrically.
        const left = r.centers[0] + tx[0] - widths[0] / 2;
        const right = r.centers.at(-1) + tx.at(-1) + widths.at(-1) / 2;
        assert.ok(Math.abs(left + total / 2) < 1e-9 && Math.abs(right - total / 2) < 1e-9);
      }
    }
  }
});

test('an icon under the cursor still reaches exactly max_zoom', () => {
  for (const [name, l] of Object.entries(LAYOUTS)) {
    const r = row(icons(8), l);
    const { scales } = magnified(r, r.centers[3], l);
    assert.equal(
      (l.base * scales[3]).toFixed(9),
      (l.base * (1 + l.bump)).toFixed(9),
      `${name}: peak icon size drifted`,
    );
  }
});

test('icon positions and plate width no longer wobble as the cursor slides', () => {
  for (const [name, l] of Object.entries(LAYOUTS)) {
    const pitch = pitchOf(l);
    for (const tiles of [icons(12), icons(6)]) {
      const r = row(tiles, l);
      const cursors = sweep(r, l);
      const frames = cursors.map((c) => magnified(r, c, l));
      // Point-sampled scales are the old behaviour: prove the wobble was real, then
      // that the cell average removes it.
      const pointFrames = cursors.map((c) => {
        const scales = r.centers.map((rc, i) =>
          r.zoomable[i] ? 1 + l.bump * zoomFalloff((c - rc) / l.radius) : 1,
        );
        const widths = scales.map((s, i) => r.bw[i] * s);
        const total = widths.reduce((a, b) => a + b, 0) + (widths.length - 1) * l.gap;
        const tx = [];
        let x = -total / 2;
        for (let i = 0; i < widths.length; i++) {
          tx.push(x + widths[i] / 2 - r.centers[i]);
          x += widths[i] + l.gap;
        }
        return { total, tx };
      });
      let worstBefore = 0;
      for (let i = 0; i < r.centers.length; i++) {
        const before = subPitchWobble(pointFrames.map((f) => f.tx[i]), cursors, pitch);
        const after = subPitchWobble(frames.map((f) => f.tx[i]), cursors, pitch);
        worstBefore = Math.max(worstBefore, before);
        assert.ok(after < 0.01, `${name}/${tiles.length}: icon ${i} still wobbles ${after}px`);
      }
      // Icons near the row centre barely wobbled even before (the common-mode and
      // partial-sum ripples cancel there), so the precondition is per row.
      assert.ok(worstBefore > 1, `${name}/${tiles.length}: row was expected to wobble`);
      const plateBefore = subPitchWobble(pointFrames.map((f) => f.total), cursors, pitch);
      const plateAfter = subPitchWobble(frames.map((f) => f.total), cursors, pitch);
      assert.ok(plateBefore > 1, `${name}: plate was expected to wobble`);
      assert.ok(plateAfter < 0.01, `${name}: plate still wobbles ${plateAfter}px`);
    }
  }
});

test('gaps stay rigid at every cursor position', () => {
  for (const [name, l] of Object.entries(LAYOUTS)) {
    const r = row(withSeparators, l);
    for (const c of sweep(r, l, 1)) {
      const { widths, tx } = magnified(r, c, l);
      for (let i = 0; i < widths.length - 1; i++) {
        const gap =
          r.centers[i + 1] + tx[i + 1] - widths[i + 1] / 2 - (r.centers[i] + tx[i] + widths[i] / 2);
        assert.ok(Math.abs(gap - l.gap) < 1e-9, `${name} @${c}: gap ${i} is ${gap}`);
      }
    }
  }
});

test('a run can never carry more mass than it has icons', () => {
  const l = LAYOUTS.tuned;
  const pitch = pitchOf(l);
  for (const tiles of [icons(1), icons(2), ['i', 'i', 's', 'i']]) {
    const r = row(tiles, l);
    const runs = zoomRuns(r.centers, r.zoomable, pitch);
    const iconCount = r.zoomable.filter(Boolean).length;
    for (const c of sweep(r, l, 0.5)) {
      assert.ok(
        continuousZoomMass(runs, c, l.radius, pitch) <= iconCount + 1e-9,
        `${tiles.join('')}: mass over ${iconCount} icons`,
      );
    }
  }
});

test('hover opens the plate and the row ends still fall off', () => {
  const l = LAYOUTS.tuned;
  const r = row(icons(12), l);
  assert.equal(envelopeOf(r, r.centers[0] - 10 * l.radius, l), r.total); // nowhere near: at rest
  const middle = envelopeOf(r, r.centers[6], l);
  const end = envelopeOf(r, r.centers[11], l);
  assert.ok(middle > r.total + 100, `hover should open the plate, got ${middle - r.total}`);
  assert.ok(end < middle, 'the last icon has neighbours on one side only');
});

test('maxZoomMass bounds the discrete mass at every cursor position', () => {
  const layout = LAYOUTS.tuned;
  const pitch = pitchOf(layout);
  const { centers, zoomable, total } = row('iiiiiiiiiiiiiiiiiiii'.split(''), layout);
  const bound = maxZoomMass(layout.radius, pitch, centers.length);
  for (let cursor = -total / 2 - layout.radius; cursor <= total / 2 + layout.radius; cursor += 7) {
    const mass = discreteZoomMass(centers, zoomable, cursor, layout.radius, pitch);
    assert.ok(mass <= bound + 1e-9, `mass ${mass} exceeds bound ${bound} at cursor ${cursor}`);
  }
});

test('maxZoomMass caps at one icon when the pitch swallows the kernel', () => {
  assert.ok(Math.abs(maxZoomMass(120, 240, 50) - 1) < 1e-12);
  assert.ok(Math.abs(maxZoomMass(120, 400, 50) - 1) < 1e-12);
});

test('maxZoomMass caps at the icon count for short rows', () => {
  const unbounded = maxZoomMass(120, 70);
  assert.ok(unbounded > 2);
  assert.equal(maxZoomMass(120, 70, 2), 2);
  assert.equal(maxZoomMass(0, 70, 5), 0);
  assert.equal(maxZoomMass(120, 0, 5), 0);
});
