import assert from 'node:assert/strict';
import test from 'node:test';

import { DESIGN_BASE, dockGeometry } from './dock-geometry.js';

test('default geometry preserves the tuned dock proportions', () => {
  assert.deepEqual(dockGeometry(), {
    base: 50,
    separatorWidth: 14,
    tileGap: 18,
    padX: 16,
    padTop: 16,
    padBottom: 16,
    marginBottom: 8,
    falloffRadius: 120,
    tooltipGap: 6,
    indicatorSize: 4,
    indicatorBottomOffset: 6,
    indicatorGap: 6,
    indicatorBottom: -10,
    plateHeight: 82,
  });
});

test('icon size changes only icon-dependent dimensions', () => {
  const geometry = dockGeometry({ iconSize: 100 });
  assert.equal(geometry.separatorWidth, 14);
  assert.equal(geometry.tileGap, 18);
  assert.equal(geometry.padTop, 16);
  assert.equal(geometry.padBottom, 16);
  assert.equal(geometry.indicatorSize, 4);
  assert.equal(geometry.indicatorBottomOffset, 6);
  assert.equal(geometry.indicatorGap, 6);
  assert.equal(geometry.indicatorBottom, -10);
  assert.equal(geometry.plateHeight, 132);
});

test('explicit padding determines height while the indicator stays bottom anchored', () => {
  const geometry = dockGeometry({ padTop: 20, padBottom: 30 });
  assert.equal(geometry.plateHeight, 100);
  assert.equal(geometry.indicatorBottom, -24);
  assert.equal(geometry.indicatorGap, 20);
});

test('explicit padding remains absolute and uniform across icon sizes', () => {
  const small = dockGeometry({ iconSize: 20, padX: 15, padY: 15 });
  assert.equal(small.padX, 15);
  assert.equal(small.padTop, 15);
  assert.equal(small.padBottom, 15);
  assert.equal(small.plateHeight, 50);

  const large = dockGeometry({ iconSize: 70, padX: 15, padY: 15 });
  assert.equal(large.padX, 15);
  assert.equal(large.padTop, 15);
  assert.equal(large.padBottom, 15);
  assert.equal(large.plateHeight, 100);
});

test('indicator offset moves only the bottom-anchored indicator', () => {
  const low = dockGeometry({ indicatorBottomOffset: 3 });
  const high = dockGeometry({ indicatorBottomOffset: 10 });
  assert.equal(low.plateHeight, high.plateHeight);
  assert.equal(low.indicatorBottom, -13);
  assert.equal(high.indicatorBottom, -6);
});

test('invalid future settings fall back to finite geometry', () => {
  assert.deepEqual(dockGeometry({ iconSize: 'invalid', padTop: Number.NaN }), dockGeometry());
  assert.equal(dockGeometry({ iconSize: -10, indicatorBottomOffset: -4 }).base, DESIGN_BASE);
});
