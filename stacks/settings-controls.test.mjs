import assert from 'node:assert/strict';
import test from 'node:test';

import { bounded, collapsed, fill, format, precision, shown, valueAt } from './ui/settings/lib/slider-value.mjs';
import { menuPlacement, pickerPlacement, tooltipPlacement, PICKER_HEIGHT } from './ui/settings/lib/overlay-place.mjs';
import { dragScroll, fades, scrollbar } from './ui/settings/lib/scroll-fx.mjs';
import { BOTTOM, LEFT, RIGHT, TOP, dragHandle, resizeEdges } from './ui/settings/lib/window-frame.mjs';

test('the value field shows the step decimals and clamps typed values', () => {
  assert.equal(precision(1), 0);
  assert.equal(precision(0.05), 2);
  assert.equal(precision(0.005), 3);
  assert.equal(format(0.4, 0.01), '0.40');
  assert.equal(format(12, 1), '12');
  assert.equal(bounded('250', 16, 180), 180);
  assert.equal(bounded('abc', 0, 1), null);
  assert.equal(bounded('-3', 0, 10), 0);
});

test('a collapsed range disables the row and pins the value to min', () => {
  // Indicator offset: max = bottom padding - indicator size can reach 0
  assert.equal(collapsed(0, 0), true);
  assert.equal(fill(0, 0, 0), 0);
  assert.equal(shown(3, 0, 0), 0);
  // a range moving under a standing value clamps the display
  assert.equal(shown(9, 0, 6), 6);
  assert.equal(fill(3, 0, 6), 0.5);
});

test('a pointer on the track snaps to the step as WebKit range inputs do', () => {
  // 158 px track, 19 px knob: the knob centre runs 9.5 .. 148.5
  assert.equal(valueAt(9.5, 158, 19, 0, 1, 0.01), 0);
  assert.equal(valueAt(148.5, 158, 19, 0, 1, 0.01), 1);
  assert.equal(valueAt(0, 158, 19, 0, 1, 0.01), 0);
  assert.equal(valueAt(79, 158, 19, 0, 1, 0.01), 0.5);
  assert.equal(valueAt(79, 158, 19, 0.25, 3, 0.05), 1.65);
  assert.equal(valueAt(60, 158, 19, 0.5523, 0.95, 0.005), 0.6973);
});

test('the pop-up menu puts the selected item over the button and stays inside', () => {
  const view = { width: 900, height: 700 };
  const button = { x: 600, y: 300, width: 120, height: 24 };
  const menu = menuPlacement(button, 2, 3, 100, view);
  // item 2's top lands where the button's top is
  assert.equal(menu.y + 5 + 1 + 2 * 24 - 1, 300);
  assert.equal(menu.x, 589);
  assert.equal(menu.width, 142);
  assert.equal(menu.height, 3 * 24 + 12);
  // near the top it is pushed down; a wide menu is pulled in from the right
  assert.equal(menuPlacement({ x: 600, y: 10, width: 120, height: 24 }, 2, 3, 100, view).y, 8);
  assert.equal(menuPlacement({ x: 800, y: 300, width: 80, height: 24 }, 0, 3, 200, view).x, 692);
});

test('the colour picker opens below the well unless it would not fit', () => {
  const view = { width: 900, height: 700 };
  const below = pickerPlacement({ x: 700, y: 100, width: 112, height: 26 }, view);
  assert.deepEqual(below, { x: 534, y: 133, above: false });
  const above = pickerPlacement({ x: 700, y: 600, width: 112, height: 26 }, view);
  assert.equal(above.above, true);
  assert.equal(above.y, 600 - PICKER_HEIGHT - 7);
});

test('tooltips centre on their target and flip at the window edges', () => {
  const view = { width: 900, height: 700 };
  const bubble = { width: 100, height: 20 };
  assert.deepEqual(tooltipPlacement({ x: 400, y: 100, width: 28, height: 28 }, bubble, view, false), { x: 364, y: 134 });
  assert.deepEqual(tooltipPlacement({ x: 400, y: 670, width: 28, height: 28 }, bubble, view, false), { x: 364, y: 644 });
  assert.deepEqual(tooltipPlacement({ x: 400, y: 100, width: 6, height: 6 }, bubble, view, true), { x: 353, y: 72 });
  assert.deepEqual(tooltipPlacement({ x: 2, y: 100, width: 6, height: 6 }, bubble, view, false).x, 6);
});

test('edge fades follow the page and leave a rubber band alone', () => {
  assert.deepEqual(fades(0, 1000, 600), { top: 0, bottom: 1 });
  assert.deepEqual(fades(22, 1000, 600), { top: 0.5, bottom: 1 });
  assert.deepEqual(fades(400, 1000, 600), { top: 1, bottom: 0 });
  // stretched past either end, that end has no fade
  assert.deepEqual(fades(-30, 1000, 600), { top: 0, bottom: 1 });
  assert.deepEqual(fades(430, 1000, 600), { top: 1, bottom: 0 });
});

test('the overlay scrollbar keeps a 28 px thumb and maps drags back', () => {
  const bar = scrollbar(0, 2000, 500);
  assert.equal(bar.scrollable, true);
  assert.equal(bar.track, 496);
  assert.equal(bar.thumb, 124);
  assert.equal(scrollbar(1500, 2000, 500).thumbTop, 372);
  assert.equal(scrollbar(0, 100000, 500).thumb, 28);
  assert.equal(scrollbar(0, 500, 500).scrollable, false);
  assert.equal(dragScroll(0, 372, 2000, 500, 496, 124), 1500);
});

test('past either end the scrollbar thumb shortens against that end of its track', () => {
  // 30 px past the top: 30 px shorter, still at the top
  assert.deepEqual(scrollbar(-30, 2000, 500), { scrollable: true, track: 496, thumb: 94, thumbTop: 0 });
  // 40 px past the bottom: 40 px shorter, still at the bottom
  const below = scrollbar(1540, 2000, 500);
  assert.equal(below.thumb, 84);
  assert.equal(below.thumbTop + below.thumb, 496);
  // it squeezes down to 10 px and no further
  assert.equal(scrollbar(-500, 2000, 500).thumb, 10);
  assert.equal(scrollbar(-500, 100000, 500).thumb, 10);
});

test('frame presses resize at the edges and move from the header', () => {
  assert.equal(resizeEdges(2, 2, 900, 650), TOP | LEFT);
  assert.equal(resizeEdges(898, 648, 900, 650), BOTTOM | RIGHT);
  assert.equal(resizeEdges(450, 649, 900, 650), BOTTOM);
  assert.equal(resizeEdges(450, 320, 900, 650), 0);
  // draggable: content topbar, sidebar brand row, far-right empty topbar
  assert.equal(dragHandle(300, 40, 900), true);
  assert.equal(dragHandle(120, 30, 900), true);
  assert.equal(dragHandle(850, 40, 900), true);
  // not: the traffic lights, the scrollbar lane, below the header
  assert.equal(dragHandle(40, 30, 900), false);
  assert.equal(dragHandle(86, 30, 900), false);
  assert.equal(dragHandle(890, 40, 900), false);
  assert.equal(dragHandle(300, 80, 900), false);
});
