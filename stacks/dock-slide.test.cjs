// The QML dock's visibility slide curve (stacks/ui/dock/lib/slide.mjs) against
// App.svelte's: the cubic-bezier, constant-speed retargets, the offset.
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');

const load = () => import(path.join(__dirname, 'ui/dock/lib/slide.mjs'));
const keyframes = () => import(path.join(__dirname, 'ui/dock/lib/keyframes.mjs'));
const close = (actual, expected, epsilon = 1e-4) =>
  assert.ok(Math.abs(actual - expected) < epsilon, `${actual} vs ${expected}`);

test('the slide curve is cubic-bezier(0.4, 0, 0.2, 1)', async () => {
  const { SLIDE_EASE } = await load();
  const { cubicBezier } = await keyframes();
  const exact = cubicBezier(0.4, 0, 0.2, 1);
  close(SLIDE_EASE(0), 0);
  close(SLIDE_EASE(1), 1);
  assert.strictEqual(SLIDE_EASE(-0.2), 0);
  assert.strictEqual(SLIDE_EASE(1.3), 1);
  for (let x = 0.05; x < 1; x += 0.05) close(SLIDE_EASE(x), exact(x), 2e-4);
});

test('a ramp eases from its start to its target over its duration', async () => {
  const { slideEaseAt, SLIDE_EASE } = await load();
  close(slideEaseAt(0, 1, 220, 0), 0);
  close(slideEaseAt(0, 1, 220, 110), SLIDE_EASE(0.5));
  close(slideEaseAt(0, 1, 220, 220), 1);
  close(slideEaseAt(0, 1, 220, 500), 1);
  // A hide reversed at 0.6 heads back up from 0.6.
  close(slideEaseAt(0.6, 1, 88, 44), 0.6 + 0.4 * SLIDE_EASE(0.5));
  // No duration: the target at once.
  assert.strictEqual(slideEaseAt(0.3, 0, 0, 0), 0);
});

test('retargets keep constant speed and the duration is truncated', async () => {
  const { rampDurationMs, slideDurationMs } = await load();
  assert.strictEqual(slideDurationMs(220.9), 220);
  assert.strictEqual(slideDurationMs(undefined), 0);
  assert.strictEqual(slideDurationMs(-5), 0);
  close(rampDurationMs(220, 1, 0), 220);
  close(rampDurationMs(220, 0.4, 1), 132);
  assert.strictEqual(rampDurationMs(220, 1, 1), 0);
});

test('the offset is the remaining travel, two decimals, none when shown', async () => {
  const { slideOffset } = await load();
  assert.strictEqual(slideOffset(0, 86), 86);
  assert.strictEqual(slideOffset(1, 86), 0);
  assert.strictEqual(slideOffset(0.333333, 86), 57.33);
  assert.strictEqual(slideOffset(1.2, 86), 0);
});
