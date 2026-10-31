import assert from 'node:assert/strict';
import test from 'node:test';

import { createRecentRequestGate, recentsEnabledFor } from './ui/dock/lib/recent-requests.mjs';

test('matching response resolves its request and carries a session-scoped id', async () => {
  const sent = [];
  const gate = createRecentRequestGate((message) => sent.push(message), {
    timeoutMs: 100,
    sessionId: 'session-a',
  });
  const result = gate.request('org.example.App');
  assert.equal(sent[0].request_id, 'session-a:1');
  assert.equal(gate.resolve('session-a:1', 'org.example.App', [{ uri: 'file:///a' }]), true);
  assert.deepEqual(await result, [{ uri: 'file:///a' }]);
  assert.equal(gate.resolve('session-a:1', 'org.example.App', []), false);
});

test('wrong-app and stale-session responses are ignored until timeout', async () => {
  const sent = [];
  const gate = createRecentRequestGate((message) => sent.push(message), {
    timeoutMs: 5,
    sessionId: 'current',
  });
  const result = gate.request('org.example.App');
  assert.equal(gate.resolve(sent[0].request_id, 'org.other.App', [{ uri: 'file:///wrong' }]), false);
  assert.equal(gate.resolve('old-session:1', 'org.example.App', [{ uri: 'file:///stale' }]), false);
  assert.deepEqual(await result, []);
});

test('cancellation resolves immediately and rejects its late response', async () => {
  const sent = [];
  const gate = createRecentRequestGate((message) => sent.push(message), {
    timeoutMs: 100,
    sessionId: 'session-b',
  });
  const result = gate.request('org.example.App');
  gate.cancelAll();
  assert.deepEqual(await result, []);
  assert.equal(gate.resolve(sent[0].request_id, 'org.example.App', [{ uri: 'file:///late' }]), false);
});

test('per-app Recent Files override wins and missing apps inherit global', () => {
  const config = {
    enabled: false,
    app_overrides: { 'org.example.App': true },
  };
  assert.equal(recentsEnabledFor(config, 'org.example.App'), true);
  assert.equal(recentsEnabledFor(config, 'org.other.App'), false);
  assert.equal(recentsEnabledFor({ enabled: true }, 'org.other.App'), true);
});
