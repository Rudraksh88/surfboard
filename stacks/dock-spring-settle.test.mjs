import assert from 'node:assert/strict';
import test from 'node:test';
import { SETTLE_OFF_PX, landingExtent, settleLevel, swingBound } from './ui/dock/lib/spring-settle.mjs';

// Reorder.qml's commit spring for a move, and its fall home.
const moved = { duration: 680, zeta: 0.38, omega: 18.5 };
const fall = { duration: 650, zeta: 0.45, omega: 20 };

test('the swing bound covers the damped response', () => {
  const { zeta, omega } = moved;
  const wd = omega * Math.sqrt(1 - zeta * zeta);
  for (let ms = 0; ms <= 680; ms += 5) {
    const t = ms / 1000;
    const response = Math.exp(-zeta * omega * t) * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t));
    assert.ok(Math.abs(response) <= swingBound(t, zeta, omega) + 1e-12, `at ${ms} ms`);
  }
});

test('a far landing stays lit past the lift fade and goes out as it settles', () => {
  const spring = { ...moved, extent: 500 };
  assert.equal(settleLevel(0, spring), 1);
  assert.equal(settleLevel(340, spring), 1);
  assert.equal(settleLevel(680, spring), 0);
  assert.equal(settleLevel(900, spring), 0);
  let last = 1;
  for (let ms = 0; ms <= 680; ms += 4) {
    const level = settleLevel(ms, spring);
    assert.ok(level <= last + 1e-12, `non-increasing at ${ms} ms`);
    last = level;
  }
});

test('a farther landing keeps its light longer', () => {
  const at = ms => [100, 300, 600].map(extent => settleLevel(ms, { ...moved, extent }));
  const [near, mid, far] = at(450);
  assert.ok(near <= mid && mid <= far && far > near);
});

test('a landing that barely moves holds no light', () => {
  // Its swings start under SETTLE_OFF_PX.
  const extent = SETTLE_OFF_PX * Math.sqrt(1 - fall.zeta * fall.zeta);
  for (let ms = 0; ms <= 650; ms += 10) assert.equal(settleLevel(ms, { ...fall, extent }), 0);
});

test('the extent counts travel and the size change', () => {
  assert.equal(landingExtent(0, 0, 30, 40, 1.25, 1, 58), 50 + 14.5);
  assert.equal(landingExtent(10, 10, 10, 10, 1, 1, 58), 0);
});
