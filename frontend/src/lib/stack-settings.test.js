import test from 'node:test';
import assert from 'node:assert/strict';
import {
  gridGlassBaseline,
  matchesPlate,
  SELECTION_OPTIONS,
  formatMegabytes,
  videoLimitKey,
  videoLimitValue,
  videoLimitOptions,
} from './stack-settings.js';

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

test('video size limits round-trip through the pop-up, null meaning none', () => {
  assert.equal(videoLimitKey(500), 500);
  assert.equal(videoLimitKey(null), 'none');
  assert.equal(videoLimitValue('none'), null);
  assert.equal(videoLimitValue(2000), 2000);
  assert.deepEqual(['100 MB', '1 GB', '1.5 GB'], [100, 1000, 1500].map(formatMegabytes));
  const options = videoLimitOptions(500);
  assert.equal(options.at(-1).value, 'none');
  assert.equal(options.find((o) => o.value === 500).label, '500 MB');
  // A hand-set limit shows as itself, in order.
  const custom = videoLimitOptions(750).map((o) => o.value);
  assert.deepEqual(custom.slice(0, 4), [100, 250, 500, 750]);
  assert.equal(videoLimitOptions(null).length, 8);
});
