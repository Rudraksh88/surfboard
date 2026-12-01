import assert from 'node:assert/strict';
import test from 'node:test';
import { BADGE_SHADOWS, badgeHoleRect, badgeShadowReach, counterBadgeLabel } from './ui/dock/lib/counter-badge.mjs';

test('old settings still show the real multi-window count', () => {
  assert.equal(counterBadgeLabel(2), '2');
  assert.equal(counterBadgeLabel(12, { size: 22 }), '12');
  assert.equal(counterBadgeLabel(123, { label: 'count' }), '123');
  assert.equal(counterBadgeLabel(3, { label: 'unknown' }), '3');
});

test('asterisk replaces any count and none leaves an empty badge', () => {
  for (const count of [2, 10, 123]) {
    assert.equal(counterBadgeLabel(count, { label: 'asterisk' }), '*');
    assert.equal(counterBadgeLabel(count, { label: 'none' }), '');
  }
});

test('disabled badges and zero or one window stay hidden in every label mode', () => {
  for (const label of ['count', 'asterisk', 'none']) {
    for (const count of [0, 1]) {
      assert.equal(counterBadgeLabel(count, { enabled: true, label }), null);
    }
    assert.equal(counterBadgeLabel(3, { enabled: false, label }), null);
  }
});

test('hiding a badge does not discard its label or appearance', () => {
  const settings = { enabled: true, label: 'asterisk', size: 28, text_color: '#ABCDEF' };
  const original = { ...settings };
  assert.equal(counterBadgeLabel(4, settings), '*');
  settings.enabled = false;
  assert.equal(counterBadgeLabel(4, settings), null);
  settings.enabled = true;
  assert.equal(counterBadgeLabel(4, settings), '*');
  assert.deepEqual(settings, original);
});

test('the hole reaches as far as the furthest shadow, plus its edge', () => {
  // 3 px of blur moved 1 px down, then the antialiased pixel.
  assert.equal(badgeShadowReach(), 5);
  assert.equal(badgeShadowReach([{ offsetY: -2, blur: 4 }]), 7);
  assert.equal(badgeShadowReach([]), 1);
  assert.ok(Object.isFrozen(BADGE_SHADOWS) && BADGE_SHADOWS.every(Object.isFrozen));
});

test('a badge hole covers its mapped rect on whole logical px', () => {
  // A zoomed badge lands between pixels: the hole grows out to them.
  assert.deepEqual(badgeHoleRect({ x: 10.4, y: -2.6, width: 31.2, height: 31.2 }),
    { x: 10, y: -3, width: 32, height: 32, radius: 0 });
  // Already whole: unchanged.
  assert.deepEqual(badgeHoleRect({ x: 4, y: 6, width: 32, height: 32 }), { x: 4, y: 6, width: 32, height: 32, radius: 0 });
  // A sliver past a pixel still claims it.
  assert.deepEqual(badgeHoleRect({ x: 0.99, y: 0, width: 0.02, height: 1 }), { x: 0, y: 0, width: 2, height: 1, radius: 0 });
});

test('a badge hole rounds its corners a px inside the footprint', () => {
  // A 22 px badge, 5 px of shadow: corner 11 + 5, zoomed 1.5x = 24.
  assert.equal(badgeHoleRect({ x: 0, y: 0, width: 48, height: 48 }, (11 + 5) * 1.5).radius, 23);
  assert.equal(badgeHoleRect({ x: 0, y: 0, width: 32, height: 32 }, 16.9).radius, 15);
  // Nothing to round off.
  assert.equal(badgeHoleRect({ x: 0, y: 0, width: 4, height: 4 }, 1).radius, 0);
  assert.equal(badgeHoleRect({ x: 0, y: 0, width: 4, height: 4 }, NaN).radius, 0);
});

test('no badge, no hole', () => {
  assert.equal(badgeHoleRect(null), null);
  assert.equal(badgeHoleRect(undefined), null);
  assert.equal(badgeHoleRect({ x: 3, y: 3, width: 0, height: 10 }), null);
  assert.equal(badgeHoleRect({ x: 3, y: 3, width: 10, height: NaN }), null);
});
