import assert from 'node:assert/strict';
import test from 'node:test';
import { createStackControl, tooltipOverlapsStack } from './stack-control.js';

test('the arrow follows the open folder through replacement, closing and failure', () => {
  const control = createStackControl();
  assert.equal(control.update({ open: true, pin: 'a' }), 'a');
  assert.equal(control.update({ open: true, pin: 'b' }), 'b', 'replacement moves the arrow');
  assert.equal(control.takeClose('a'), false, 'a stale folder cannot close the replacement');
  assert.equal(control.update({ open: true, pin: null }), null, 'closing reverts the arrow at once');
  assert.equal(control.update({ open: true, pin: 'b' }), 'b');
  assert.equal(control.update({ open: false, pin: null, error: 'disconnected' }), null);
  assert.equal(control.takeClose('b'), false);
});

test('rapid clicks alternate close and reopen, including during the close animation', () => {
  const control = createStackControl();
  control.update({ open: true, pin: 'a' });
  assert.equal(control.takeClose('a'), true, 'the arrow closes');
  assert.equal(control.takeClose('a'), false, 'the next click reopens before any host report');
  control.update({ open: true, pin: null }); // helper reports closing
  assert.equal(control.takeClose('a'), false, 'a click while closing reopens (reversal)');
  control.update({ open: true, pin: 'a' }); // reopen published
  assert.equal(control.takeClose('a'), true);
});

test('a captured arrow press still closes if dismissal wins before release', () => {
  const control = createStackControl();
  control.update({ open: true, pin: 'a' });
  assert.equal(control.press('a'), true);
  control.update({ open: true, pin: null }); // focus loss started closing
  control.update({ open: false, pin: null }); // and finished
  assert.equal(control.takeClose('a'), true, 'release is still a close, not a reopen');
  assert.equal(control.takeClose('a'), false, 'the next deliberate click can reopen');
});

test('other pins, cancellation and presses on a closed folder cannot close', () => {
  const control = createStackControl();
  control.update({ open: true, pin: 'a' });
  control.press('a');
  assert.equal(control.takeClose('b'), false);
  control.press('a');
  control.update({ open: false });
  control.cancelPress();
  assert.equal(control.takeClose('a'), false, 'pointer left the dock');
  assert.equal(control.press('a'), false, 'nothing open: a press is a normal folder press');
  assert.equal(control.takeClose('a'), false);
});

test('tooltips hide only where they would overlap the stack zone', () => {
  const zone = [-150, 32]; // Fan bottom row: pill to the left of the folder, icon over it
  assert.equal(tooltipOverlapsStack(0, 80, zone), true, 'the folder itself');
  assert.equal(tooltipOverlapsStack(-120, 80, zone), true, 'a neighbour under the pill');
  assert.equal(tooltipOverlapsStack(-300, 80, zone), false, 'far left clears the pill');
  assert.equal(tooltipOverlapsStack(120, 80, zone), false, 'right of the icon, beyond the gap');
  assert.equal(tooltipOverlapsStack(75, 80, zone), true, 'inside the clearance gap');
  assert.equal(tooltipOverlapsStack(75, 80, zone, 0), false);
  assert.equal(tooltipOverlapsStack(0, 80, null), false, 'no stack, no suppression');
  assert.equal(tooltipOverlapsStack(0, 80, 'wide'), false);
});
