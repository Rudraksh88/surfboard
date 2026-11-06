import assert from 'node:assert/strict';
import test from 'node:test';

import {
  buildThumbnailWindows,
  isThumbnailEligible,
  resolveThumbnailPick,
  thumbnailAnchors,
  thumbnailSpecKey,
} from './ui/dock/lib/thumbnail-session.mjs';

const keyOf = (group) => group.key;

test('thumbnail eligibility respects availability, separators, and the single-window toggle', () => {
  const one = { windows: [{ uuid: 'a' }] };
  const two = { windows: [{ uuid: 'a' }, { uuid: 'b' }] };
  assert.equal(isThumbnailEligible(two), true);
  assert.equal(isThumbnailEligible(one), false);
  assert.equal(isThumbnailEligible(one, { singleWindow: true }), true);
  assert.equal(isThumbnailEligible(two, { available: false }), false);
  assert.equal(isThumbnailEligible(two, { isSeparator: () => true }), false);
});

test('window projection includes every live field that changes popup presentation', () => {
  const group = {
    name: 'Fallback',
    windows: [{ uuid: 'a', title: '', minimized: 1, active: 0 }],
  };
  assert.deepEqual(buildThumbnailWindows(group), [
    {
      uuid: 'a', title: 'Fallback', minimized: true, active: false,
      maximized: false, closeable: true, minimizable: true, maximizable: true,
    },
  ]);
  const locked = {
    name: 'App',
    windows: [{ uuid: 'b', title: 'B', maximized: 1, closeable: false, minimizable: false, maximizable: false }],
  };
  assert.deepEqual(buildThumbnailWindows(locked), [
    {
      uuid: 'b', title: 'B', minimized: false, active: false,
      maximized: true, closeable: false, minimizable: false, maximizable: false,
    },
  ]);
});

test('window buttons resolve to minimize and maximize toggles, within capabilities', () => {
  const session = { token: 't', key: 'tile', g: { app_id: 'app', windows: [{ uuid: 'a' }, { uuid: 'b' }, { uuid: 'c' }] } };
  const current = {
    key: 'tile',
    app_id: 'app',
    windows: [
      { uuid: 'a', maximized: false },
      { uuid: 'b', maximized: true, minimized: true },
      { uuid: 'c', minimizable: false, maximizable: false },
    ],
  };
  const pick = (id) => resolveThumbnailPick(session, 't', id, [current], keyOf);
  assert.deepEqual(pick('minimize:a'), { type: 'minimize', uuid: 'a' });
  assert.deepEqual(pick('maximize:a'), { type: 'windowstate', uuid: 'a', state: 'maximized', on: true });
  assert.deepEqual(pick('maximize:b'), { type: 'windowstate', uuid: 'b', state: 'maximized', on: false });
  // A minimized window's button unminimizes it.
  assert.deepEqual(pick('minimize:b'), { type: 'windowstate', uuid: 'b', state: 'minimized', on: false });
  // Not allowed: nothing is sent.
  assert.equal(pick('minimize:c'), null);
  assert.equal(pick('maximize:c'), null);
  assert.equal(pick('maximize:unknown'), null);
  assert.equal(resolveThumbnailPick(session, 'stale', 'minimize:a', [current], keyOf), null);
});

test('complete spec key changes for geometry as well as window state', () => {
  const base = {
    token: 'session:1',
    offsetX: 10,
    arrowOffsetX: 14,
    bottom: 120,
    icon: 'icon',
    windows: [{ uuid: 'a', active: false }],
  };
  assert.notEqual(thumbnailSpecKey(base), thumbnailSpecKey({ ...base, offsetX: 20 }));
  assert.notEqual(thumbnailSpecKey(base), thumbnailSpecKey({ ...base, arrowOffsetX: 20 }));
  assert.notEqual(
    thumbnailSpecKey(base),
    thumbnailSpecKey({ ...base, windows: [{ uuid: 'a', active: true }] }),
  );
});

test('thumbnail body stays at rest while its arrow follows the visual centre', () => {
  assert.deepEqual(thumbnailAnchors(-420, -452.5), {
    offsetX: -420,
    arrowOffsetX: -452.5,
  });
  assert.deepEqual(thumbnailAnchors(180, Number.NaN), {
    offsetX: 180,
    arrowOffsetX: 180,
  });
  assert.deepEqual(thumbnailAnchors(Number.NaN, Number.NaN), {
    offsetX: 0,
    arrowOffsetX: 0,
  });
});

test('picks require the current token, group identity, original uuid, and close capability', () => {
  const session = {
    token: 'session:2',
    key: 'tile',
    g: { app_id: 'app', windows: [{ uuid: 'a' }, { uuid: 'gone' }] },
  };
  const current = {
    key: 'tile',
    app_id: 'app',
    windows: [{ uuid: 'a', closeable: true }, { uuid: 'later' }],
  };
  assert.deepEqual(
    resolveThumbnailPick(session, 'session:2', 'activate:a', [current], keyOf),
    { type: 'activate', uuid: 'a' },
  );
  assert.equal(resolveThumbnailPick(session, 'stale', 'activate:a', [current], keyOf), null);
  assert.equal(resolveThumbnailPick(session, 'session:2', 'activate:later', [current], keyOf), null);
  assert.equal(
    resolveThumbnailPick(
      session,
      'session:2',
      'close:a',
      [{ ...current, windows: [{ uuid: 'a', closeable: false }] }],
      keyOf,
    ),
    null,
  );
});
