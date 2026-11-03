import assert from 'node:assert/strict';
import test from 'node:test';

import {
  LINE_PX, listStep, rangeKey, revealTarget, scrollTarget, typeSelect,
} from './ui/settings/lib/keyboard.mjs';

test('keys scroll the column by WebKit steps and stay in range', () => {
  assert.equal(scrollTarget('down', 100, 800, 2000), 100 + LINE_PX);
  assert.equal(scrollTarget('up', 20, 800, 2000), 0);
  assert.equal(scrollTarget('pagedown', 100, 800, 2000), 800);
  assert.equal(scrollTarget('space', 100, 800, 2000), 800);
  assert.equal(scrollTarget('shiftspace', 900, 800, 2000), 200);
  assert.equal(scrollTarget('pageup', 300, 800, 2000), 0);
  assert.equal(scrollTarget('end', 0, 800, 2000), 2000);
  assert.equal(scrollTarget('home', 1500, 800, 2000), 0);
  assert.equal(scrollTarget('down', 1990, 800, 2000), 2000);
  // a short view still pages by at least a line
  assert.equal(scrollTarget('pagedown', 0, 20, 2000), LINE_PX);
  assert.equal(scrollTarget('left', 0, 800, 2000), null);
  assert.equal(scrollTarget('', 0, 800, 2000), null);
});

test('a focused control scrolls clear of the edge fades, moving as little as it can', () => {
  // already clear of both fades
  assert.equal(revealTarget(300, 340, 200, 600, 2000, 44), null);
  // above: its top lands one margin below the edge
  assert.equal(revealTarget(150, 190, 200, 600, 2000, 44), 106);
  // below: its bottom lands one margin above the edge
  assert.equal(revealTarget(800, 840, 200, 600, 2000, 44), 284);
  // near the content's ends the scroll clamps
  assert.equal(revealTarget(10, 40, 300, 600, 2000, 44), 0);
  assert.equal(revealTarget(2560, 2590, 1900, 600, 2000, 44), 2000);
  // within a margin of an end it goes to the end, where that fade is off
  assert.equal(revealTarget(60, 90, 300, 600, 2000, 44), 0);
  assert.equal(revealTarget(2500, 2540, 1500, 600, 2000, 44), 2000);
  // taller than the room: its top shows
  assert.equal(revealTarget(800, 1500, 200, 600, 2000, 44), 756);
  // a sub-pixel move is no move
  assert.equal(revealTarget(243.7, 280, 200, 600, 2000, 44), null);
});

test('range keys step, page a tenth and jump to the ends, snapped to the step', () => {
  assert.equal(rangeKey('right', 10, 0, 100, 1), 11);
  assert.equal(rangeKey('up', 10, 0, 100, 1), 11);
  assert.equal(rangeKey('left', 10, 0, 100, 1), 9);
  assert.equal(rangeKey('down', 0, 0, 100, 1), 0);
  assert.equal(rangeKey('pageup', 10, 0, 100, 1), 20);
  assert.equal(rangeKey('pagedown', 5, 0, 100, 1), 0);
  assert.equal(rangeKey('home', 40, 16, 180, 1), 16);
  assert.equal(rangeKey('end', 40, 16, 180, 1), 180);
  // hue: 0..359 pages by 36
  assert.equal(rangeKey('pageup', 0, 0, 359, 1), 36);
  // fractional steps keep their decimals and a page is a whole number of steps
  assert.equal(rangeKey('right', 0.4, 0, 1, 0.05), 0.45);
  assert.equal(rangeKey('pageup', 0.4, 0, 1, 0.05), 0.5);
  assert.equal(rangeKey('right', 0.95, 0, 1, 0.05), 1);
  // a page never moves less than a step
  assert.equal(rangeKey('pageup', 2, 0, 6, 4), 4);
  // an off-step value snaps from min
  assert.equal(rangeKey('right', 10.3, 0, 100, 1), 11);
  // keys that do not apply, and an empty range
  assert.equal(rangeKey('space', 10, 0, 100, 1), null);
  assert.equal(rangeKey('right', 0, 0, 0, 1), null);
});

test('list keys move a highlight and stop at the ends', () => {
  assert.equal(listStep('down', 0, 9), 1);
  assert.equal(listStep('down', 8, 9), 8);
  assert.equal(listStep('up', 0, 9), 0);
  assert.equal(listStep('up', 4, 9), 3);
  assert.equal(listStep('home', 4, 9), 0);
  assert.equal(listStep('end', 4, 9), 8);
  assert.equal(listStep('down', -1, 3), 0);
  assert.equal(listStep('up', -1, 3), 2);
  assert.equal(listStep('pagedown', 0, 3), null);
  assert.equal(listStep('down', 0, 0), null);
});

test('type-select finds a prefix from the highlight and cycles one letter', () => {
  const labels = ['Automatic', 'Always on', 'Always off', 'Never'];
  assert.equal(typeSelect(labels, 'n', 0), 3);
  assert.equal(typeSelect(labels, 'N', -1), 3);
  // one letter moves past the highlight and wraps
  assert.equal(typeSelect(labels, 'a', 0), 1);
  assert.equal(typeSelect(labels, 'a', 2), 0);
  // the same letter again keeps cycling
  assert.equal(typeSelect(labels, 'aa', 1), 2);
  // a longer prefix may stay on the highlight
  assert.equal(typeSelect(labels, 'alw', 1), 1);
  assert.equal(typeSelect(labels, 'always of', 1), 2);
  assert.equal(typeSelect(labels, 'x', 0), -1);
  assert.equal(typeSelect([], 'a', 0), -1);
  assert.equal(typeSelect(labels, '', 0), -1);
});
