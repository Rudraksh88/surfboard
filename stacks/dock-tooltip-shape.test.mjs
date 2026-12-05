import test from 'node:test';
import assert from 'node:assert/strict';
import { tooltipMinWidth } from './ui/dock/lib/tooltip-shape.mjs';

// The user's glass tooltip (2026-12-05): radius 16, arrow 8 high, half 8,
// shoulder 4.8, inset 1, padding_y 7 (box height 18 + 2 * 7).
const glass = { outline_style: 'glass', radius: 6, glass_radius: 16, arrow_height: 8, arrow_half: 8, shoulder: 4.8, inset: 1 };

test('a glass tooltip keeps the arrow and both shoulders under its straight run', () => {
  // corner min(16, (32 - 2) / 2) = 15; body 2 * (15 + 8 + 4.8 + 2) = 59.6
  assert.equal(tooltipMinWidth(glass, 32), 62);
});

test('the plain outline uses its own radius', () => {
  // corner 6; body 2 * (6 + 8 + 4.8 + 2) = 41.6
  assert.equal(tooltipMinWidth({ ...glass, outline_style: 'dual' }, 32), 44);
});

test('defaults stand in for settings not received yet', () => {
  // radius 5, half 6.3, shoulder 4, inset 1: body 2 * (5 + 6.3 + 4 + 2) = 34.6
  assert.equal(tooltipMinWidth(undefined, 30), 37);
  assert.equal(tooltipMinWidth({}, 30), 37);
});

test('a wide arrow is not squeezed below its own half', () => {
  // half 20 needs a body of 20 / 0.22 = 90.9 before the cap lets it be whole
  const wide = { radius: 0, arrow_height: 8, arrow_half: 20, shoulder: 0, inset: 0 };
  assert.equal(tooltipMinWidth(wide, 30), 91);
});

test('without an arrow the body keeps a straight run as long as its corner', () => {
  // corner min(16, (32 - 2) / 2) = 15; body 45
  assert.equal(tooltipMinWidth({ ...glass, arrow_height: 0 }, 32), 47);
});

test('a fractional arrow height leaves the body its rounded-up room', () => {
  // window 32 + 9; body height 32 + 9 - 8.5 - 2 = 30.5, corner 15.25
  assert.equal(tooltipMinWidth({ ...glass, arrow_height: 8.5 }, 32), 63);
});
