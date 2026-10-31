import assert from 'node:assert/strict';
import test from 'node:test';

import {
  createMenuTokenSource,
  isCurrentMenuResult,
  resolveCurrentMenuGroup,
  resolveOriginalWindow,
  resolveOriginalWindows,
} from './ui/dock/lib/menu-session.mjs';

test('menu tokens are monotonic within a frontend session', () => {
  const next = createMenuTokenSource({ sessionId: 'session-a' });
  assert.equal(next(), 'session-a:1');
  assert.equal(next(), 'session-a:2');
  const reloaded = createMenuTokenSource({ sessionId: 'session-b' });
  assert.equal(reloaded(), 'session-b:1');
});

test('menu results must name the exact currently-open menu', () => {
  assert.equal(isCurrentMenuResult({ token: 'session:2' }, 'session:2'), true);
  assert.equal(isCurrentMenuResult({ token: 'session:2' }, 'session:1'), false);
  assert.equal(isCurrentMenuResult({ token: 'session:2' }, ''), false);
  assert.equal(isCurrentMenuResult(null, 'session:2'), false);
});

test('dispatch re-resolves the current group without crossing app identity', () => {
  const keyOf = (g) => g.key;
  const opened = { key: 'tile', g: { app_id: 'org.example.App', windows: [{ uuid: 'old' }] } };
  const current = { key: 'tile', app_id: 'org.example.App', windows: [{ uuid: 'new' }] };
  assert.equal(resolveCurrentMenuGroup(opened, [current], keyOf), current);
  assert.equal(
    resolveCurrentMenuGroup(opened, [{ ...current, app_id: 'org.other.App' }], keyOf),
    null,
  );
  assert.equal(resolveCurrentMenuGroup(opened, [], keyOf), null);
});

test('single-window dispatch refreshes state without retargeting its UUID', () => {
  const opened = {
    g: { windows: [{ uuid: 'original', maximized: false }] },
  };
  const refreshed = { uuid: 'original', maximized: true };
  const replacement = { uuid: 'replacement', maximized: false };
  assert.equal(resolveOriginalWindow(opened, { windows: [refreshed, replacement] }), refreshed);
  assert.equal(resolveOriginalWindow(opened, { windows: [replacement] }), null);
  assert.equal(
    resolveOriginalWindow({ g: { windows: [refreshed, replacement] } }, { windows: [refreshed] }),
    null,
  );
});

test('bulk dispatch refreshes original UUIDs without including later windows', () => {
  const opened = { g: { windows: [{ uuid: 'a' }, { uuid: 'b' }] } };
  const refreshedB = { uuid: 'b', minimized: true };
  const laterC = { uuid: 'c', minimized: false };
  assert.deepEqual(resolveOriginalWindows(opened, { windows: [refreshedB, laterC] }), [refreshedB]);
});
