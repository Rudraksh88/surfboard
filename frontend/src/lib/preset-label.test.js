import test from 'node:test';
import assert from 'node:assert/strict';

import { presetSubtitle, savedWhen } from './preset-label.js';

const NOON = new Date(2026, 7, 21, 12, 0, 0).getTime();
const day = (n) => NOON - n * 24 * 60 * 60 * 1000;

test('recent saves read as words, older ones as dates', () => {
  assert.equal(savedWhen(NOON - 60_000, NOON), 'today');
  assert.equal(savedWhen(day(1), NOON), 'yesterday');
  // inside the week: the weekday alone is enough to place it
  assert.equal(savedWhen(day(3), NOON), new Date(day(3)).toLocaleDateString(undefined, { weekday: 'long' }));
  assert.match(savedWhen(day(30), NOON), /Jul/);
  assert.match(savedWhen(day(400), NOON), /2025/);
});

test('a clock skewed into the future still reads as today', () => {
  assert.equal(savedWhen(NOON + 60_000, NOON), 'today');
});

test('missing halves take their separator with them', () => {
  assert.equal(presetSubtitle({ saved_ms: day(1), version: '0.1.0' }, NOON), 'Saved yesterday · v0.1.0');
  assert.equal(presetSubtitle({ saved_ms: day(1), version: '' }, NOON), 'Saved yesterday');
  assert.equal(presetSubtitle({ saved_ms: null, version: '0.1.0' }, NOON), 'v0.1.0');
  assert.equal(presetSubtitle({}, NOON), '');
});
