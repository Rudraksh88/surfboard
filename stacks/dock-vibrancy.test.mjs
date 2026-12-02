import assert from 'node:assert/strict';
import test from 'node:test';
import {
  BACKDROP_STEP, DARK_FROM, DARK_INACTIVE, LIGHT_BELOW, LIGHT_PER_ALPHA, REFERENCE_BACKDROP, darkDotAlpha,
  nextBackdrop, nextDark,
  plusDarkerAlpha, separatorLift, vibrantLift,
} from './ui/dock/lib/vibrancy.mjs';

const over = (white, d) => white + d * (1 - white);
const vibrant = (lift, d) => lift + d * (1 - lift / LIGHT_PER_ALPHA);

test('each vibrant element matches its old white at the reference plate', () => {
  for (const white of [0.22, 0.45, 1]) {
    const lift = vibrantLift(white);
    assert.ok(Math.abs(vibrant(lift, REFERENCE_BACKDROP) - over(white, REFERENCE_BACKDROP)) < 1e-12);
  }
});

test('a lit separator brightens from its rest white to the active dot\'s', () => {
  assert.equal(separatorLift(0), vibrantLift(0.22));
  assert.equal(separatorLift(1), vibrantLift(1));
  assert.ok(separatorLift(0.5) > separatorLift(0) && separatorLift(0.5) < separatorLift(1));
  assert.equal(separatorLift(undefined), separatorLift(0));
  assert.equal(separatorLift(3), separatorLift(1));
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

test('marks go dark over light backdrops, with a gap against flicker', () => {
  assert.equal(nextDark(false, 0.3), false);
  assert.equal(nextDark(false, DARK_FROM - 0.01), false);
  assert.equal(nextDark(false, DARK_FROM), true);
  // Inside the gap each keeps its state.
  assert.equal(nextDark(true, 0.5), true);
  assert.equal(nextDark(false, 0.5), false);
  assert.equal(nextDark(true, LIGHT_BELOW - 0.01), false);
  // No reading: as it was.
  assert.equal(nextDark(true, -1), true);
  assert.equal(nextDark(false, undefined), false);
  assert.ok(LIGHT_BELOW < 0.5 && DARK_FROM > 0.5);
});

test('plus-darker subtracts its amount over the probed backdrop', () => {
  const overBlack = (alpha, d) => d * (1 - alpha);
  for (const b of [0.56, 0.7, 0.95]) {
    for (const lift of [vibrantLift(0.22), vibrantLift(0.45)]) {
      assert.ok(Math.abs(overBlack(plusDarkerAlpha(lift, b), b) - (b - lift)) < 1e-12);
    }
  }
  // Clamped at black, as plus-darker is.
  assert.equal(plusDarkerAlpha(vibrantLift(1), 0.6), 1);
  assert.equal(plusDarkerAlpha(0, 0.8), 0);
  assert.equal(plusDarkerAlpha(0.3, undefined), 1);
});

test('the dark active dot is solid black, the others lighter than their light lift', () => {
  for (const b of [0.56, 0.725, 0.95]) {
    assert.equal(darkDotAlpha(true, b), 1);
    const inactive = darkDotAlpha(false, b);
    assert.ok(inactive > 0 && inactive < plusDarkerAlpha(vibrantLift(0.45), b));
    assert.ok(Math.abs(b * (1 - inactive) - (b - DARK_INACTIVE)) < 1e-12);
  }
});

test('a mark keeps its backdrop unless it is dark and the reading moved visibly', () => {
  assert.equal(nextBackdrop(false, -1, 0.3), -1);        // light: never taken
  assert.equal(nextBackdrop(false, 0.7, 0.3), 0.7);
  assert.equal(nextBackdrop(true, -1, 0.7), 0.7);        // first dark reading
  assert.equal(nextBackdrop(true, 0.7, 0.703), 0.7);     // under a step
  assert.equal(nextBackdrop(true, 0.7, 0.72), 0.72);
  assert.equal(nextBackdrop(true, 0.7, -1), 0.7);        // no reading
  // A step moves the dark dots by under one 8-bit level.
  for (const b of [LIGHT_BELOW, 0.56, 0.7, 0.95]) {
    const moved = (b + BACKDROP_STEP) * (1 - darkDotAlpha(false, b)) - (b + BACKDROP_STEP - DARK_INACTIVE);
    assert.ok(Math.abs(moved) < 1 / 255);
  }
});
