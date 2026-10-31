// The QML dock's keyframe player (stacks/ui/dock/lib/keyframes.mjs) against
// CSS semantics: per-interval timing, sparse properties, fills, iterations.
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');

const load = () => import(path.join(__dirname, 'ui/dock/lib/keyframes.mjs'));
const close = (actual, expected, epsilon = 1e-4) =>
  assert.ok(Math.abs(actual - expected) < epsilon, `${actual} vs ${expected}`);

test('cubic-bezier matches the keyword curves', async () => {
  const { cubicBezier } = await load();
  const ease = cubicBezier(0.25, 0.1, 0.25, 1);
  close(ease(0), 0);
  close(ease(1), 1);
  close(ease(0.5), 0.8024033877399112, 1e-5);
  const easeInOut = cubicBezier(0.42, 0, 0.58, 1);
  close(easeInOut(0.5), 0.5, 1e-6);
  close(cubicBezier(0, 0, 1, 1)(0.3), 0.3, 1e-6);
});

test('bounce a: apex at 50.85% with the rise, each half on its own curve', async () => {
  const { sample, cubicBezier } = await load();
  const vars = { rise: 27, size: 50 };
  close(sample('launch-bounce-a', 0, vars).transform.ty, 0);
  close(sample('launch-bounce-a', 600 * 0.5085, vars).transform.ty, -27);
  // Rising half: cubic-bezier(0, 0, 0.42, 1) over 0 → 50.85%.
  const t = 150;
  const expected = -27 * cubicBezier(0, 0, 0.42, 1)(t / (600 * 0.5085));
  close(sample('launch-bounce-a', t, vars).transform.ty, expected);
  // Falling half: cubic-bezier(0.58, 0, 1, 1).
  const fall = 450;
  const local = (fall / 600 - 0.5085) / (1 - 0.5085);
  close(sample('launch-bounce-a', fall, vars).transform.ty, -27 + 27 * cubicBezier(0.58, 0, 1, 1)(local));
  // Infinite: the next cycle repeats.
  close(sample('launch-bounce-a', 600 + t, vars).transform.ty, expected);
  assert.strictEqual(sample('launch-bounce-a', 0, vars).transform.sx, 1);
});

test('bounce c: the element curve applies per interval, scale with the hop', async () => {
  const { sample, cubicBezier } = await load();
  const vars = { rise: 27, size: 50 };
  const curve = cubicBezier(0.3, 0, 0.3, 1);
  // Halfway through 12% → 40%.
  const at = 940 * 0.26;
  const p = curve(0.5);
  const value = sample('launch-bounce-c', at, vars).transform;
  close(value.ty, -15 * p);
  close(value.sx, 1.09 + (0.93 - 1.09) * p);
  close(value.sy, 0.9 + (1.12 - 0.9) * p);
});

test('bounce m holds rest from 86% to the end of each cycle', async () => {
  const { sample } = await load();
  const vars = { rise: 27, size: 50 };
  close(sample('launch-bounce-m', 1120 * 0.44, vars).transform.ty, -19);
  close(sample('launch-bounce-m', 1120 * 0.9, vars).transform.ty, 0);
  close(sample('launch-bounce-m', 1120 * 0.99, vars).transform.ty, 0);
});

test('icon-enter interpolates each property between its own keyframes', async () => {
  const { sample } = await load();
  const start = sample('icon-enter', 0);
  close(start.opacity, 0);
  close(start.blur, 10);
  close(start.transform.sx, 0.42);
  close(start.transform.ty, 22);
  // Opacity: 22% → 100% holds 1. Blur: 22% → 46% goes 2 → 0.
  const mid = sample('icon-enter', 460 * 0.34);
  close(mid.opacity, 1);
  close(mid.blur, 1);
  close(mid.transform.ty, 6 + (-3 - 6) * 0.5);
  close(mid.transform.sx, 0.8 + (1.08 - 0.8) * 0.5);
  // Blur stays 0 after 46%.
  close(sample('icon-enter', 460 * 0.6).blur, 0);
  // `both`: held at the end.
  const end = sample('icon-enter', 5000);
  close(end.transform.sx, 1);
  close(end.opacity, 1);
});

test('icon-exit runs one curve to its held end', async () => {
  const { sample, cubicBezier } = await load();
  const p = cubicBezier(0.4, 0, 0.6, 1)(0.5);
  const mid = sample('icon-exit', 150);
  close(mid.opacity, 1 - p);
  close(mid.blur, 8 * p);
  close(mid.transform.sx, 1 + (0.3 - 1) * p);
  close(mid.transform.ty, 20 * p);
  close(sample('icon-exit', 1000).opacity, 0);
});

test('pin-flash ends at the underlying value (no fill)', async () => {
  const { sample } = await load();
  close(sample('pin-flash', 460 * 0.3).transform.sx, 1.28);
  close(sample('pin-flash', 460 * 0.62).transform.sx, 0.94);
  assert.strictEqual(sample('pin-flash', 460), null);
});

test('a lingering bounce lands on the next cycle boundary', async () => {
  const { nextBoundary } = await load();
  assert.strictEqual(nextBoundary('launch-bounce-a', 1000, 1000), 1000);
  assert.strictEqual(nextBoundary('launch-bounce-a', 1000, 1001), 1600);
  assert.strictEqual(nextBoundary('launch-bounce-a', 1000, 2200), 2200);
  assert.strictEqual(nextBoundary('launch-bounce-m', 0, 1500), 2240);
});
