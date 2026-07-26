import assert from 'node:assert/strict';
import test from 'node:test';

import { DESIGN_BASE, dockExclusiveZone, dockGeometry } from './dock-geometry.js';

test('default geometry preserves the tuned dock proportions', () => {
  assert.deepEqual(dockGeometry(), {
    base: 50,
    maxZoom: 1.8,
    zoomBump: 0.8,
    separatorWidth: 14,
    tileGap: 20,
    padX: 16,
    padTop: 16,
    padBottom: 16,
    marginBottom: 8,
    reservedTopClearance: 0,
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
  const geometry = dockGeometry({ iconSize: 72 });
  assert.equal(geometry.separatorWidth, 14);
  assert.equal(geometry.tileGap, 20);
  assert.equal(geometry.padTop, 16);
  assert.equal(geometry.padBottom, 16);
  assert.equal(geometry.indicatorSize, 4);
  assert.equal(geometry.indicatorBottomOffset, 6);
  assert.equal(geometry.indicatorGap, 6);
  assert.equal(geometry.indicatorBottom, -10);
  assert.equal(geometry.plateHeight, 104);
});

test('explicit padding determines height while the indicator stays bottom anchored', () => {
  const geometry = dockGeometry({ padTop: 20, padBottom: 30 });
  assert.equal(geometry.plateHeight, 100);
  assert.equal(geometry.indicatorBottom, -24);
  assert.equal(geometry.indicatorGap, 20);
});

test('explicit padding remains absolute and uniform across icon sizes', () => {
  const small = dockGeometry({ iconSize: 24, padX: 15, padY: 15 });
  assert.equal(small.padX, 15);
  assert.equal(small.padTop, 15);
  assert.equal(small.padBottom, 15);
  assert.equal(small.plateHeight, 54);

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

test('host-equivalent bounds keep dependent geometry physically valid', () => {
  const geometry = dockGeometry({
    iconSize: 200,
    maxZoom: 5,
    padBottom: 7,
    indicatorBottomOffset: 20,
    marginBottom: 80,
    reservedTopClearance: 80,
    falloffRadius: 4,
  });
  assert.equal(geometry.base, 96);
  assert.equal(geometry.maxZoom, 2.5);
  assert.equal(geometry.zoomBump, 1.5);
  assert.equal(geometry.indicatorBottomOffset, 3);
  assert.equal(geometry.indicatorGap, 0);
  assert.equal(geometry.marginBottom, 48);
  assert.equal(geometry.reservedTopClearance, 48);
  assert.equal(geometry.falloffRadius, 40);
});

test('invalid future settings fall back to finite geometry', () => {
  assert.deepEqual(dockGeometry({ iconSize: 'invalid', padTop: Number.NaN }), dockGeometry());
  assert.equal(dockGeometry({ iconSize: -10, indicatorBottomOffset: -4 }).base, 24);
});

test('floating margin is cancelled from the raw exclusive zone', () => {
  const zone = dockExclusiveZone({
    restingHeight: 82,
    bottomFill: 8,
    floatingMargin: 8,
    topClearance: 0,
  });
  assert.equal(zone, 82);
  // Layer-shell adds the 8px window margin, putting the boundary at the
  // floating plate's visible top: 82px plate + 8px float.
  assert.equal(zone + 8, 90);
});

test('top clearance remains an explicit positive gap above the plate', () => {
  assert.equal(dockExclusiveZone({
    restingHeight: 82,
    bottomFill: 8,
    floatingMargin: 8,
    topClearance: 12,
  }), 94);
});

test('docked mode also keeps zero top clearance flush', () => {
  const zone = dockExclusiveZone({
    restingHeight: 82,
    bottomFill: 0,
    floatingMargin: 8,
    topClearance: 0,
  });
  assert.equal(zone, 74);
  // The helper's docked margin/radius compensation preserves this invariant:
  // effective boundary = raw zone + configured floating margin.
  assert.equal(zone + 8, 82);
});
