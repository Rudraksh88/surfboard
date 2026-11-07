import assert from 'node:assert/strict';
import test from 'node:test';

import { gateLine, stuckEligible, STUCK_MS, watchdogEligible, WATCHDOG_MS } from './ui/dock/lib/startup-gate.mjs';

const onScreen = {
  done: false, reveal: false, ready: true, tiles: 12,
  slideReady: true, stacked: true, plateShown: true, stackWaiting: false, hidden: false, sliding: false,
};

test('the watchdog watches a dock on screen whose startup reveal has not begun', () => {
  assert.equal(watchdogEligible(onScreen), true);
  assert.equal(WATCHDOG_MS, 1000);
});

test('a begun or finished reveal is never the watchdog\'s', () => {
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { reveal: true })), false);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { done: true })), false);
});

test('the watchdog waits while the reveal legitimately waits', () => {
  // Hidden, or still sliding in: the reveal starts once the row is on screen.
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { hidden: true })), false);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { sliding: true })), false);
  // Only an active, bounded stacking wait suspends recovery.
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { stacked: false, stackWaiting: true })), false);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { slideReady: false })), false);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { ready: false })), false);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { tiles: 0 })), false);
});

test('a reveal lost before the plate was shown is the watchdog\'s, unmapped or not', () => {
  // The plate gets its width from the reveal; without it neither the plate
  // nor the window above it ever maps.
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { plateShown: false, stacked: false })), true);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { plateShown: false, stacked: true })), true);
});

test('a shown plate without an active stacking wait cannot disable recovery', () => {
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { stacked: false })), true);
  assert.equal(watchdogEligible(Object.assign({}, onScreen, { pending: true, stacked: false })), true);
});

test('the gate line lists every key in order, unknown ones as ?', () => {
  const line = gateLine({ step: 'schedule:already-pending', pending: true, tiles: 3, hidden: false, frameQueue: 0 });
  assert.equal(line,
    'step=schedule:already-pending attempt=? evaluations=? mounted=? pending=true decoded=? decoding=? waiters=? '
    + 'layoutSignaled=? plateShown=? ready=? tiles=3 slideReady=? stacked=? stackWaiting=? hidden=false sliding=? frameQueue=0');
});

test('the stuck check covers what the watchdog waits for, never a hidden or revealing dock', () => {
  assert.equal(STUCK_MS, 3000);
  assert.ok(STUCK_MS > WATCHDOG_MS);
  // Whatever the watchdog watches, the stuck check watches too.
  assert.equal(stuckEligible(onScreen), true);
  // A stuck slide, an unsettled row or an endless stacking wait: the
  // watchdog never arms, the stuck check does.
  for (const stuck of [{ sliding: true }, { slideReady: false }, { ready: false }, { stackWaiting: true }]) {
    const state = Object.assign({}, onScreen, stuck);
    assert.equal(watchdogEligible(state), false);
    assert.equal(stuckEligible(state), true);
  }
  assert.equal(stuckEligible(Object.assign({}, onScreen, { hidden: true })), false);
  assert.equal(stuckEligible(Object.assign({}, onScreen, { reveal: true })), false);
  assert.equal(stuckEligible(Object.assign({}, onScreen, { done: true })), false);
  assert.equal(stuckEligible(Object.assign({}, onScreen, { tiles: 0 })), false);
});
