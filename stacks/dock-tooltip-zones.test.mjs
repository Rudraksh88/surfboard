import assert from 'node:assert/strict';
import test from 'node:test';
import { WHOLE_BAND, parseMenuZone, tooltipObstructed, tooltipOverlapsSpan } from './ui/dock/lib/tooltip-zones.mjs';

test('tooltips hide only where they would overlap the stack zone', () => {
  const zone = [-150, 32]; // Fan bottom row: pill to the left of the folder, icon over it
  assert.equal(tooltipOverlapsSpan(0, 80, zone), true, 'the folder itself');
  assert.equal(tooltipOverlapsSpan(-120, 80, zone), true, 'a neighbour under the pill');
  assert.equal(tooltipOverlapsSpan(-300, 80, zone), false, 'far left clears the pill');
  assert.equal(tooltipOverlapsSpan(120, 80, zone), false, 'right of the icon, beyond the gap');
  assert.equal(tooltipOverlapsSpan(75, 80, zone), true, 'inside the clearance gap');
  assert.equal(tooltipOverlapsSpan(75, 80, zone, 0), false);
  assert.equal(tooltipOverlapsSpan(0, 80, null), false, 'no stack, no suppression');
  assert.equal(tooltipOverlapsSpan(0, 80, 'wide'), false);
});

test('an open menu hides the tooltips under any of its surfaces', () => {
  // Root menu centred on the icon, a submenu slid down beside it on the right.
  const spans = [[-130, 130], [118, 213], null];
  assert.equal(tooltipObstructed(0, 80, spans), true, 'the right-clicked icon');
  assert.equal(tooltipObstructed(180, 80, spans), true, 'under the submenu');
  assert.equal(tooltipObstructed(-200, 80, spans), false, 'free space on the left');
  assert.equal(tooltipObstructed(270, 80, spans), false, 'past the submenu and the gap');
  assert.equal(tooltipObstructed(-1e6, 80, [WHOLE_BAND]), true, 'before the first report');
  assert.equal(tooltipObstructed(0, 80, []), false, 'nothing reaches the band');
  assert.equal(tooltipObstructed(0, 80, null), false);
});

test('menu zone reports are all-or-nothing', () => {
  assert.deepEqual(parseMenuZone([[-130, 130], [118.5, 213]]), [[-130, 130], [118.5, 213]]);
  assert.deepEqual(parseMenuZone([]), []);
  for (const bad of [null, 'wide', [[1, 0]], [[0, 1], [2]], [[0, NaN]], [[0, Infinity]], [[0, '9']]]) {
    assert.equal(parseMenuZone(bad), null, JSON.stringify(bad));
  }
});
