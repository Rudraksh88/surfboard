import assert from 'node:assert/strict';
import test from 'node:test';

import { dockGeometry } from './dock-geometry.js';

test('default geometry preserves the tuned dock proportions', () => {
  assert.deepEqual(dockGeometry(), {
    base: 50,
    separatorWidth: 14,
    tileGap: 18,
    padX: 16,
    padTop: 15,
    padBottom: 17,
    marginBottom: 8,
    falloffRadius: 120,
    tooltipGap: 6,
    indicatorSize: 4,
    indicatorGap: 6,
    indicatorEdgeClearance: 7,
    indicatorBottom: -10,
    plateHeight: 82,
  });
});

test('icon size scales the complete dock geometry proportionally', () => {
  const geometry = dockGeometry(100);
  assert.equal(geometry.separatorWidth, 28);
  assert.equal(geometry.tileGap, 36);
  assert.equal(geometry.padTop, 30);
  assert.equal(geometry.padBottom, 34);
  assert.equal(geometry.indicatorSize, 8);
  assert.equal(geometry.indicatorGap, 12);
  assert.equal(geometry.indicatorEdgeClearance, 14);
  assert.equal(geometry.indicatorBottom, -20);
  assert.equal(geometry.plateHeight, 164);
});

test('indicator gap expands the plate without collapsing edge clearance', () => {
  const compact = dockGeometry(50, 4);
  const spacious = dockGeometry(50, 9);
  assert.equal(compact.indicatorEdgeClearance, spacious.indicatorEdgeClearance);
  assert.equal(spacious.padBottom - compact.padBottom, 5);
  assert.equal(spacious.plateHeight - compact.plateHeight, 5);
  assert.equal(spacious.indicatorBottom, -13);
});

test('invalid future settings fall back to finite geometry', () => {
  assert.deepEqual(dockGeometry('invalid', Number.NaN), dockGeometry());
  assert.equal(dockGeometry(-10, -4).indicatorGap, 0);
});
