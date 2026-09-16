import test from 'node:test';
import assert from 'node:assert/strict';
import { createRasterWorkQueue } from './raster-work.js';

test('raster builds wait through motion and yield between jobs', async () => {
  const turns = [];
  let moving = true;
  const enqueue = createRasterWorkQueue((fn) => turns.push(fn), () => moving);
  const built = [];
  const first = enqueue(() => { built.push(1); return 'first'; });
  const second = enqueue(() => { built.push(2); return 'second'; });
  assert.equal(turns.length, 1);
  await turns.shift()();
  assert.deepEqual(built, []);
  moving = false;
  await turns.shift()();
  assert.deepEqual(built, [1]);
  moving = true; // pointer re-enters before the next idle turn
  await turns.shift()();
  assert.deepEqual(built, [1]);
  moving = false;
  await turns.shift()();
  assert.deepEqual(await Promise.all([first, second]), ['first', 'second']);
  assert.deepEqual(built, [1, 2]);
  assert.equal(turns.length, 0);
});

test('a failed build does not strand later work and an empty queue restarts', async () => {
  const turns = [];
  const enqueue = createRasterWorkQueue((fn) => turns.push(fn), () => false);
  const failed = assert.rejects(enqueue(() => { throw new Error('decode'); }), /decode/);
  const next = enqueue(() => 2);
  await turns.shift()();
  await failed;
  await turns.shift()();
  assert.equal(await next, 2);
  const restarted = enqueue(() => 3);
  await turns.shift()();
  assert.equal(await restarted, 3);
});
