import test from 'node:test';
import assert from 'node:assert/strict';
import {
  rasterLadder,
  rasterRungFor,
  RASTER_STEP,
  rebuildCanvasLayers,
  restingRasterMode,
  keepRefinedRaster,
} from './icon-raster.js';
import { cellZoomFalloff } from './zoom-envelope.js';

test('barely entering the zoom envelope keeps the resting rendering path', () => {
  const base = 50, dpr = 2, radius = 120, pitch = 70;
  for (const inset of [0, 0.1, 1, 3, 5]) {
    const scale = 1 + 0.8 * cellZoomFalloff(radius + pitch / 2 - inset, radius, pitch);
    assert.equal(restingRasterMode(false, base, scale, dpr), true);
  }
});

test('edge rendering hysteresis resists tremor and scales with device pixels', () => {
  for (const base of [24, 50, 96]) {
    for (const dpr of [1, 1.5, 2]) {
      let resting = false;
      const sequence = [[0.4, true], [0.7, true], [0.9, true], [1.1, false],
        [0.9, false], [0.6, false], [0.4, true], [0, true]];
      for (const [growth, expected] of sequence) {
        resting = restingRasterMode(resting, base, 1 + growth / (base * dpr), dpr);
        assert.equal(resting, expected);
      }
    }
  }
});

test('refined textures cannot remain oversized on a resting neighbour', () => {
  assert.equal(keepRefinedRaster(102, 100, 100), false);
  assert.equal(keepRefinedRaster(102, 100.2, 100), false);
  assert.equal(keepRefinedRaster(100, 100, 100), true);
  assert.equal(keepRefinedRaster(null, 100, 100), false);
  // A rounded resting rung is still valid on a fractional device grid.
  assert.equal(keepRefinedRaster(101, 100.6, 101), true);
});

test('refinement keeps growth slack but limits shrinking to pixel rounding', () => {
  assert.equal(keepRefinedRaster(150, 152, 100), true);
  assert.equal(keepRefinedRaster(150, 154, 100), false);
  assert.equal(keepRefinedRaster(152, 150, 100), false);
  assert.equal(keepRefinedRaster(150, 149.6, 100), true);
  assert.equal(keepRefinedRaster(150, 149.4, 100), false);
});

test('canvas relayer repaints every backing store after restoring display', () => {
  const events = [];
  const record = (id) => {
    const style = {};
    Object.defineProperty(style, 'display', {
      set(value) {
        events.push(`${id}:${value === 'none' ? 'hide' : 'show'}`);
      },
    });
    return { id, node: { style } };
  };
  const records = new Set([record('a'), record('b')]);

  rebuildCanvasLayers(
    records,
    () => events.push('layout'),
    (rec) => events.push(`${rec.id}:paint`),
  );

  assert.deepEqual(events, [
    'a:hide',
    'b:hide',
    'layout',
    'a:show',
    'a:paint',
    'b:show',
    'b:paint',
  ]);
});

test('ladder spans resting size to full zoom in device pixels', () => {
  const ladder = rasterLadder({ base: 60, faceMax: 108, dpr: 2 });
  assert.equal(ladder[0], 120);
  assert.equal(ladder[ladder.length - 1], 216);
  for (let i = 1; i < ladder.length; i++) assert.ok(ladder[i] > ladder[i - 1]);
});

test('no rung is more than one step above the one below it', () => {
  const ladder = rasterLadder({ base: 44, faceMax: 44 * 2.5, dpr: 1.5 });
  for (let i = 1; i < ladder.length; i++) {
    // -1 absorbs the rounding to whole device pixels
    assert.ok((ladder[i] - 1) / ladder[i - 1] <= RASTER_STEP);
  }
});

test('no zoom means a single rung', () => {
  assert.deepEqual(rasterLadder({ base: 50, faceMax: 50, dpr: 2 }), [100]);
});

test('small rasters make progress even when a step rounds to the same pixel', () => {
  const ladder = rasterLadder({ base: 8, faceMax: 12, step: 1.05 });
  assert.deepEqual(ladder, [8, 9, 10, 11, 12]);
});

test('moving rasters stay within 6% plus pixel rounding of the held size', () => {
  for (const base of [24, 48, 60, 96]) {
    for (const dpr of [1, 1.5, 2]) {
      const ladder = rasterLadder({ base, faceMax: base * 2.5, dpr });
      for (let scale = 1; scale <= 2.5; scale += 0.003) {
        const px = rasterRungFor(ladder, { base, scale, dpr });
        const shown = base * scale * dpr;
        assert.ok(shown <= px * 1.06 + 0.5);
        assert.ok(px <= shown + 0.5);
      }
    }
  }
});

test('the states you can stare at land exactly on a rung', () => {
  const ladder = rasterLadder({ base: 60, faceMax: 108, dpr: 2 });
  assert.equal(rasterRungFor(ladder, { base: 60, scale: 1, dpr: 2 }), 120); // rest
  assert.equal(rasterRungFor(ladder, { base: 60, scale: 1.8, dpr: 2 }), 216); // full zoom
});

test('a rung never holds more pixels than the icon is shown with', () => {
  const ladder = rasterLadder({ base: 60, faceMax: 108, dpr: 2 });
  for (let s = 1; s <= 1.8001; s += 0.01) {
    const px = rasterRungFor(ladder, { base: 60, scale: s, dpr: 2 });
    const shown = 60 * s * 2;
    assert.ok(px <= shown + 0.5, `rung ${px} over-samples ${shown.toFixed(1)} (scale ${s.toFixed(2)})`);
    assert.ok(px * RASTER_STEP >= shown, `rung ${px} is more than one step under ${shown.toFixed(1)}`);
  }
});

test('a scale below resting still gets the resting rung, not nothing', () => {
  const ladder = rasterLadder({ base: 60, faceMax: 108, dpr: 2 });
  assert.equal(rasterRungFor(ladder, { base: 60, scale: 0.4, dpr: 2 }), 120);
});

test('degenerate inputs still produce a usable rung', () => {
  const ladder = rasterLadder({ base: NaN, faceMax: undefined, dpr: 0 });
  assert.ok(ladder.length >= 1 && ladder[0] >= 8);
  assert.equal(rasterRungFor([], { base: 60 }), 0);
});

import { areaResample } from './icon-raster.js';

const rgba = (px) => {
  const out = new Uint8ClampedArray(px.length * 4);
  px.forEach(([r, g, b, a], i) => out.set([r, g, b, a], i * 4));
  return out;
};

test('a flat colour survives the resample', () => {
  const src = rgba(Array.from({ length: 16 }, () => [10, 200, 30, 255]));
  const out = areaResample(src, 4, 4, 2, 2);
  for (let i = 0; i < out.length; i += 4) {
    assert.deepEqual([out[i], out[i + 1], out[i + 2], out[i + 3]], [10, 200, 30, 255]);
  }
});

test('a 2x2 checkerboard averages to grey, not to one of its cells', () => {
  const src = rgba([
    [0, 0, 0, 255], [255, 255, 255, 255],
    [255, 255, 255, 255], [0, 0, 0, 255],
  ]);
  const out = areaResample(src, 2, 2, 1, 1);
  assert.ok(Math.abs(out[0] - 128) <= 1, `expected ~128, got ${out[0]}`);
  assert.equal(out[3], 255);
});

test('fractional coverage weights the partial source pixel', () => {
  // 3 -> 2: each output covers 1.5 source pixels
  const src = rgba([[0, 0, 0, 255], [120, 120, 120, 255], [240, 240, 240, 255]]);
  const out = areaResample(src, 3, 1, 2, 1);
  assert.ok(Math.abs(out[0] - 40) <= 1, `left ${out[0]}`); // (0*1 + 120*0.5)/1.5
  assert.ok(Math.abs(out[4] - 200) <= 1, `right ${out[4]}`); // (120*0.5 + 240*1)/1.5
});

test('a transparent pixel cannot bleed its colour into an opaque one', () => {
  const src = rgba([
    [255, 0, 0, 255], [0, 255, 0, 0],
    [0, 255, 0, 0], [0, 255, 0, 0],
  ]);
  const out = areaResample(src, 2, 2, 1, 1);
  assert.equal(out[3], 64); // a quarter covered
  assert.deepEqual([out[0], out[1], out[2]], [255, 0, 0]); // the red is undiluted
});

test('a widened footprint band-limits without changing the output size', () => {
  // The fractional-scale case: mips stored on the device grid (dpr 2) but shown
  // through a 0.75 composite downscale must not carry detail finer than the
  // output grid. footprint 4/3 widens each output pixel's averaging window by
  // exactly that ratio; a 1px impulse then spreads into its neighbours instead
  // of surviving at full contrast, and total energy is unchanged.
  const px = [];
  for (let x = 0; x < 8; x++) px.push([x === 4 ? 240 : 0, 0, 0, 255]);
  const same = areaResample(rgba(px), 8, 1, 8, 1);
  const limited = areaResample(rgba(px), 8, 1, 8, 1, 4 / 3);
  assert.equal(same[4 * 4], 240); // footprint 1 at 1:1 is the identity
  assert.ok(limited[4 * 4] < 240, `impulse survived at ${limited[4 * 4]}`);
  assert.ok(limited[3 * 4] > 0 || limited[5 * 4] > 0, 'impulse did not spread');
  const sum = (out) => {
    let total = 0;
    for (let i = 0; i < out.length; i += 4) total += out[i];
    return total;
  };
  assert.ok(Math.abs(sum(limited) - sum(same)) <= 3, `energy drifted: ${sum(limited)} vs ${sum(same)}`);
});

test('shrinking a stroke keeps its energy instead of dropping or doubling it', () => {
  // One bright column in 8. Shrunk 2x, it pairs with a dark neighbour, so the
  // row's total is halved — the mean is preserved, which is what "no energy lost
  // or doubled" means for an average. A bilinear step that missed the column
  // would land near 0, one that snapped to it near 255.
  const px = [];
  for (let y = 0; y < 8; y++)
    for (let x = 0; x < 8; x++) px.push([x === 3 ? 255 : 0, 0, 0, 255]);
  const out = areaResample(rgba(px), 8, 8, 4, 4);
  let sum = 0;
  for (let i = 0; i < out.length; i += 4) sum += out[i];
  assert.ok(Math.abs(sum / 4 - 255 / 2) < 2, `row energy drifted: ${sum / 4}`);
});
