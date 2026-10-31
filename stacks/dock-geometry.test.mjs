import assert from 'node:assert/strict';
import test from 'node:test';

import {
  DESIGN_BASE,
  dockExclusiveZone,
  dockGeometry,
  fitIconSize,
  hiddenLaunchBounceClearance,
  hiddenLaunchBounceOffset,
  launchBounceRise,
} from './ui/dock/lib/dock-geometry.mjs';
import { maxZoomMass } from './ui/dock/lib/zoom-envelope.mjs';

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
    indicatorSize: 6,
    indicatorBottomOffset: 6,
    indicatorGap: 4,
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
  assert.equal(geometry.indicatorSize, 6);
  assert.equal(geometry.indicatorBottomOffset, 6);
  assert.equal(geometry.indicatorGap, 4);
  assert.equal(geometry.indicatorBottom, -10);
  assert.equal(geometry.plateHeight, 104);
});

test('explicit padding determines height while the indicator stays bottom anchored', () => {
  const geometry = dockGeometry({ padTop: 20, padBottom: 30 });
  assert.equal(geometry.plateHeight, 100);
  assert.equal(geometry.indicatorBottom, -24);
  assert.equal(geometry.indicatorGap, 18);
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
  assert.equal(geometry.indicatorBottomOffset, 1);
  assert.equal(geometry.indicatorGap, 0);
  assert.equal(geometry.marginBottom, 48);
  assert.equal(geometry.reservedTopClearance, 48);
  assert.equal(geometry.falloffRadius, 40);
});

test('invalid future settings fall back to finite geometry', () => {
  assert.deepEqual(dockGeometry({ iconSize: 'invalid', padTop: Number.NaN }), dockGeometry());
  assert.equal(dockGeometry({ iconSize: -10, indicatorBottomOffset: -4 }).base, 24);
});

test('indicator size is bounded by its setting range and available bottom padding', () => {
  assert.equal(dockGeometry({ indicatorSize: 2 }).indicatorSize, 2);
  assert.equal(dockGeometry({ indicatorSize: 99 }).indicatorSize, 12);
  const compact = dockGeometry({ padBottom: 5, indicatorSize: 12, indicatorBottomOffset: 8 });
  assert.equal(compact.indicatorSize, 5);
  assert.equal(compact.indicatorBottomOffset, 0);
  assert.equal(compact.indicatorGap, 0);
});

test('launch bounce preserves rest and softens the magnified rise', () => {
  assert.equal(launchBounceRise(1), 27);
  assert.ok(Math.abs(launchBounceRise(1.8) - 37.8) < 1e-9);
  for (const base of [24, 50, 96]) {
    for (const scale of [1, 1.3, 1.8, 2.5]) {
      assert.ok(launchBounceRise(scale) >= 27);
      if (scale > 1) assert.ok(launchBounceRise(scale) < 27 * scale);
      assert.ok(base + hiddenLaunchBounceClearance(base, base * scale)
        >= base * scale + launchBounceRise(scale));
    }
  }
});

test('hidden launch-bounce clearance covers magnification and every bounce peak', () => {
  // Default 50px -> 90px: 40px face overflow + 37.8px peak rise.
  assert.equal(hiddenLaunchBounceClearance(50, 90), 78);

  // With no magnification the existing 30px safety floor remains the largest.
  assert.equal(hiddenLaunchBounceClearance(50, 50), 30);

  // At the normalized layout maximum Elastic remains the limiting variant:
  // (240 - 96) + 240 * 0.42 = 244.8px, rounded outward.
  assert.equal(hiddenLaunchBounceClearance(96, 240), 245);
});

test('hidden launch-bounce offset follows the full slide progress', () => {
  const clearance = 78;
  assert.equal(hiddenLaunchBounceOffset(1, clearance), 0);
  assert.equal(hiddenLaunchBounceOffset(0.5, clearance), clearance / 2);
  assert.ok(Math.abs(hiddenLaunchBounceOffset(0.2, clearance) - clearance * 0.8) < 1e-9);
  assert.equal(hiddenLaunchBounceOffset(0, clearance), clearance);

  // Out-of-range bridge values clamp to stable endpoints, and the hide path is
  // monotonic rather than introducing another late-frame reversal or snap.
  assert.equal(hiddenLaunchBounceOffset(2, clearance), 0);
  assert.equal(hiddenLaunchBounceOffset(-1, clearance), clearance);
  const hideFrames = [1, 0.8, 0.6, 0.4, 0.2, 0].map((progress) =>
    hiddenLaunchBounceOffset(progress, clearance),
  );
  for (let i = 1; i < hideFrames.length; i++) {
    assert.ok(hideFrames[i] >= hideFrames[i - 1]);
  }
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
  // The helper folds its docked zero-margin deviation into the raw zone:
  // effective boundary = raw zone + configured floating margin.
  assert.equal(zone + 8, 82);
});

test('fitIconSize keeps the configured size when the row fits', () => {
  const options = { iconSize: 58, maxZoom: 2.0, tileGap: 16, padX: 12 };
  assert.equal(
    fitIconSize(options, { iconCount: 8, separatorCount: 1, availableWidth: 1920 }),
    58,
  );
  // no tiles / no screen info: nothing to solve against
  assert.equal(fitIconSize(options, { iconCount: 0, availableWidth: 1920 }), 58);
  assert.equal(fitIconSize(options, { iconCount: 8 }), 58);
});

test('fitIconSize shrinks a crowded row until the magnified envelope fits', () => {
  const options = { iconSize: 58, maxZoom: 2.0, tileGap: 16, padX: 12 };
  const fit = { iconCount: 28, separatorCount: 2, availableWidth: 1920, edgeMargin: 8 };
  const size = fitIconSize(options, fit);
  assert.ok(size < 58, `expected a shrink, got ${size}`);
  assert.ok(size >= 24);
  // the invariant the fit promises: resting row + worst-case zoom growth + side
  // padding stays inside the screen minus the edge margins…
  const need = (iconSize) => {
    const g = dockGeometry({ ...options, iconSize });
    const rest =
      fit.iconCount * g.base +
      fit.separatorCount * g.separatorWidth +
      (fit.iconCount + fit.separatorCount - 1) * g.tileGap;
    const mass = maxZoomMass(g.falloffRadius, g.base + g.tileGap, fit.iconCount);
    return rest + g.base * g.zoomBump * mass + 2 * g.padX;
  };
  assert.ok(need(size) <= fit.availableWidth - 2 * fit.edgeMargin);
  // …and it is the LARGEST such size.
  assert.ok(need(size + 1) > fit.availableWidth - 2 * fit.edgeMargin);
});

test('fitIconSize floors at the minimum icon size', () => {
  const options = { iconSize: 96, maxZoom: 2.5, tileGap: 20, padX: 16 };
  assert.equal(fitIconSize(options, { iconCount: 200, availableWidth: 1280 }), 24);
});
