import test from 'node:test';
import assert from 'node:assert/strict';
import { gridGlassBaseline, matchesPlate, SELECTION_OPTIONS } from './stack-settings.js';

test('the Grid glass baseline is its own copy, else the plate it matched', () => {
  const plate = { radius: 28 };
  assert.equal(gridGlassBaseline({ grid: { glass: null } }, plate), plate);
  const own = { radius: 40 };
  assert.equal(gridGlassBaseline({ grid: { glass: own } }, plate), own);
  assert.equal(gridGlassBaseline(undefined, plate), plate);
});

test('Match dock plate follows whether the Grid has its own glass', () => {
  assert.equal(matchesPlate({ glass: null }), true);
  assert.equal(matchesPlate({}), true);
  assert.equal(matchesPlate({ glass: { radius: 28 } }), false);
});

test('selection choices are the host keys', () => {
  assert.deepEqual(SELECTION_OPTIONS.map((o) => o.value), ['white', 'system', 'custom']);
});
