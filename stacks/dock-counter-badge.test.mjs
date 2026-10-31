import assert from 'node:assert/strict';
import test from 'node:test';
import { counterBadgeLabel } from './ui/dock/lib/counter-badge.mjs';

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
