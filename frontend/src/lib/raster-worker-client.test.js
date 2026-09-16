import test from 'node:test';
import assert from 'node:assert/strict';
import { createRasterWorkerClient } from './raster-worker-client.js';

test('uploads each master once and matches out-of-order raster replies', async () => {
  const sent = [];
  const worker = { postMessage: (data) => sent.push(data) };
  const raster = createRasterWorkerClient(worker);
  const master = {};
  let reads = 0;
  const read = () => { reads++; return { data: new Uint8ClampedArray(16), width: 2, height: 2 }; };
  const first = raster(master, read, 10, 1);
  const second = raster(master, read, 12, 4 / 3);
  assert.equal(reads, 1);
  assert.equal(sent[0].sourceId, sent[1].sourceId);
  assert.equal(sent[1].pixels, undefined);
  assert.equal(sent[1].footprint, 4 / 3);
  worker.onmessage({ data: { id: sent[1].id, pixels: 'second' } });
  worker.onmessage({ data: { id: sent[0].id, pixels: 'first' } });
  assert.deepEqual(await Promise.all([first, second]), ['first', 'second']);
});

test('worker failure rejects outstanding and future requests for fallback', async () => {
  let terminated = false;
  const worker = { postMessage() {}, terminate() { terminated = true; } };
  const raster = createRasterWorkerClient(worker);
  const read = () => ({ data: new Uint8ClampedArray(4), width: 1, height: 1 });
  const first = assert.rejects(raster({}, read, 1, 1), /worker failed/);
  const second = assert.rejects(raster({}, read, 1, 1), /worker failed/);
  worker.onerror();
  await Promise.all([first, second]);
  assert.equal(terminated, true);
  await assert.rejects(raster({}, read, 1, 1), /worker failed/);
});
