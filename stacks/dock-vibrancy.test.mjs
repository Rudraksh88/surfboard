import assert from 'node:assert/strict';
import test from 'node:test';
import { LIGHT_PER_ALPHA, REFERENCE_BACKDROP, vibrantLift } from './ui/dock/lib/vibrancy.mjs';

const over = (white, d) => white + d * (1 - white);
const vibrant = (lift, d) => lift + d * (1 - lift / LIGHT_PER_ALPHA);

test('each vibrant element matches its old white at the reference plate', () => {
  for (const white of [0.22, 0.45, 1]) {
    const lift = vibrantLift(white);
    assert.ok(Math.abs(vibrant(lift, REFERENCE_BACKDROP) - over(white, REFERENCE_BACKDROP)) < 1e-12);
  }
});

test('vibrancy lets the backdrop through: brighter over light, dimmer over dark', () => {
  const lift = vibrantLift(0.45);
  assert.ok(vibrant(lift, 0.6) > over(0.45, 0.6));
  assert.ok(vibrant(lift, 0.05) < over(0.45, 0.05));
});

test('out-of-range and missing inputs clamp', () => {
  assert.equal(vibrantLift(0), 0);
  assert.equal(vibrantLift(-1), 0);
  assert.equal(vibrantLift(undefined), 0);
  assert.equal(vibrantLift(2), vibrantLift(1));
  assert.equal(vibrantLift(1, 0), 1);
});
