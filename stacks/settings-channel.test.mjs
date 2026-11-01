import assert from 'node:assert/strict';
import test from 'node:test';

import { createPatchChannel } from './ui/settings/lib/settings-channel.mjs';

function manualFrames() {
  const callbacks = new Map();
  let next = 1;
  return {
    schedule: (callback) => {
      const id = next++;
      callbacks.set(id, callback);
      return id;
    },
    cancel: (id) => callbacks.delete(id),
    fire: () => {
      const batch = [...callbacks.values()];
      callbacks.clear();
      for (const callback of batch) callback();
    },
    size: () => callbacks.size,
  };
}

test('previews within one frame coalesce into a single patch message', () => {
  const sent = [];
  const frames = manualFrames();
  const channel = createPatchChannel((m) => sent.push(m), {
    previewType: 'layoutpreview',
    commitType: 'layoutcommit',
    ...frames,
  });
  channel.preview('icon_size', 52);
  channel.preview('tile_gap', 18);
  channel.preview('icon_size', 54);
  assert.equal(sent.length, 0);
  frames.fire();
  assert.deepEqual(sent, [
    { type: 'layoutpreview', patch: { icon_size: 54, tile_gap: 18 } },
  ]);
});

test('grouped paths build nested patches without clobbering siblings', () => {
  const sent = [];
  const frames = manualFrames();
  const channel = createPatchChannel((m) => sent.push(m), {
    previewType: 'surfacepreview',
    commitType: 'surfacecommit',
    ...frames,
  });
  channel.preview('plate', 'radius', 30);
  channel.preview('tooltip', 'feather', 1.5);
  channel.preview('plate', 'k', 0.82);
  frames.fire();
  assert.deepEqual(sent, [
    {
      type: 'surfacepreview',
      patch: { plate: { radius: 30, k: 0.82 }, tooltip: { feather: 1.5 } },
    },
  ]);
});

test('commit folds queued preview values in and cancels the pending frame', () => {
  const sent = [];
  const frames = manualFrames();
  const channel = createPatchChannel((m) => sent.push(m), {
    previewType: 'behaviorpreview',
    commitType: 'behaviorcommit',
    ...frames,
  });
  channel.preview('hover_delay_ms', 120);
  channel.commit('thumbnail_dwell_ms', 400);
  assert.deepEqual(sent, [
    {
      type: 'behaviorcommit',
      patch: { hover_delay_ms: 120, thumbnail_dwell_ms: 400 },
    },
  ]);
  frames.fire();
  assert.equal(sent.length, 1, 'cancelled frame must not send a stale preview');
});

test('reset drops queued previews and forwards extra fields', () => {
  const sent = [];
  const frames = manualFrames();
  const channel = createPatchChannel((m) => sent.push(m), {
    previewType: 'surfacepreview',
    commitType: 'surfacecommit',
    resetType: 'resetsurface',
    ...frames,
  });
  channel.preview('plate', 'radius', 30);
  channel.reset({ target: 'plate' });
  assert.deepEqual(sent, [{ type: 'resetsurface', target: 'plate' }]);
  frames.fire();
  assert.equal(sent.length, 1);
  assert.equal(frames.size(), 0);
});

test('reset without a resetType only clears local queue', () => {
  const sent = [];
  const frames = manualFrames();
  const channel = createPatchChannel((m) => sent.push(m), {
    previewType: 'p',
    commitType: 'c',
    ...frames,
  });
  channel.preview('a', 1);
  channel.reset();
  frames.fire();
  assert.deepEqual(sent, []);
});
