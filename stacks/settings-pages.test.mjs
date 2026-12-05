import assert from 'node:assert/strict';
import test from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';

import {
  gridGlassBaseline,
  popupGlassBaseline,
  matchesPlate,
  SELECTION_OPTIONS,
  formatMegabytes,
  videoLimitKey,
  videoLimitValue,
  videoLimitOptions,
  VIEW_OPTIONS,
  SORT_OPTIONS,
  formatMebibytes,
  cacheSizeOptions,
  cachedPreviews,
  groupedCount,
} from './ui/settings/lib/stack-settings.mjs';
import {
  ruleApplications, matches, override, overrideMode, modeEnabled, MODE_OPTIONS, rulesCount,
} from './ui/settings/lib/recent-rules.mjs';
import { SORTS } from './ui/dock/lib/folder-menu.mjs';

// Ported from frontend/src/lib/stack-settings.test.js.
test('the Grid glass baseline is its own copy, else the plate it matched', () => {
  const plate = { radius: 28 };
  assert.equal(gridGlassBaseline({ grid: { glass: null } }, plate), plate);
  const own = { radius: 40 };
  assert.equal(gridGlassBaseline({ grid: { glass: own } }, plate), own);
  assert.equal(gridGlassBaseline(undefined, plate), plate);
});

test('the popup glass baseline is its own copy, else the plate it matched', () => {
  const plate = { radius: 28 };
  assert.equal(popupGlassBaseline({ glass: null, corner_radius: 10 }, plate), plate);
  assert.equal(popupGlassBaseline({ corner_radius: 10 }, plate), plate);
  const own = { background_opacity: 0.6 };
  assert.equal(popupGlassBaseline({ glass: own }, plate), own);
  assert.equal(popupGlassBaseline(undefined, plate), plate);
});

test('Match dock plate follows whether the Grid has its own glass', () => {
  assert.equal(matchesPlate({ glass: null }), true);
  assert.equal(matchesPlate({}), true);
  assert.equal(matchesPlate({ glass: { radius: 28 } }), false);
});

test('selection choices are the host keys; sorts are the folder menu\'s', () => {
  assert.deepEqual(SELECTION_OPTIONS.map((o) => o.value), ['white', 'system', 'custom']);
  assert.deepEqual(SORT_OPTIONS, SORTS);
});

test('video size limits round-trip through the pop-up, null meaning none', () => {
  assert.equal(videoLimitKey(500), 500);
  assert.equal(videoLimitKey(null), 'none');
  assert.equal(videoLimitValue('none'), null);
  assert.equal(videoLimitValue(2000), 2000);
  assert.deepEqual(['100 MB', '1 GB', '1.5 GB'], [100, 1000, 1500].map(formatMegabytes));
  const options = videoLimitOptions(500);
  assert.equal(options[options.length - 1].value, 'none');
  assert.equal(options.find((o) => o.value === 500).label, '500 MB');
  // A hand-set limit shows as itself, in order.
  const custom = videoLimitOptions(750).map((o) => o.value);
  assert.deepEqual(custom.slice(0, 4), [100, 250, 500, 750]);
  assert.equal(videoLimitOptions(null).length, 8);
});

test('cache sizes read in binary units and keep a hand-set size', () => {
  assert.deepEqual([32, 64, 1024, 1536, 4096].map(formatMebibytes), ['32 MiB', '64 MiB', '1 GiB', '1.5 GiB', '4 GiB']);
  assert.equal(cacheSizeOptions(64).length, 8);
  assert.deepEqual(cacheSizeOptions(100).map((o) => o.value).slice(0, 4), [32, 64, 100, 128]);
  assert.equal(cachedPreviews(64), 1024);
  assert.deepEqual(VIEW_OPTIONS.map((o) => o.value), ['fan', 'grid']);
});

test('the cache hint groups thousands as toLocaleString("en-US") does', () => {
  for (const mib of [32, 64, 128, 256, 512, 1024, 2048, 4096]) {
    assert.equal(groupedCount(cachedPreviews(mib)), cachedPreviews(mib).toLocaleString('en-US'));
  }
  assert.equal(groupedCount(999), '999');
  assert.equal(groupedCount(1234567), '1,234,567');
});

test('rule rows: the catalog plus rule-only ids, sorted by name', () => {
  const catalog = [
    { app_id: 'org.kde.konsole', name: 'Konsole', icon: 'data:a' },
    { app_id: 'firefox', name: 'Firefox', icon: 'data:b' },
    { app_id: 'kitty', name: 'kitty', icon: null },
  ];
  const rows = ruleApplications(catalog, { 'org.custom.app': true, firefox: false }, { 'zed.dev': false });
  assert.deepEqual(rows.map((a) => a.app_id), ['firefox', 'kitty', 'org.kde.konsole', 'org.custom.app', 'zed.dev']);
  assert.deepEqual(rows[3], { app_id: 'org.custom.app', name: 'org.custom.app', icon: null });
  assert.deepEqual(ruleApplications(null, null, null), []);
});

test('the search matches names and ids, trimmed and case-insensitive', () => {
  const app = { app_id: 'org.kde.dolphin', name: 'Dolphin' };
  assert.equal(matches(app, ''), true);
  assert.equal(matches(app, '  DOLPH '), true);
  assert.equal(matches(app, 'kde.dol'), true);
  assert.equal(matches(app, 'konsole'), false);
});

test('a rule reads as Automatic, Always on or Always off and back', () => {
  const rules = { a: true, b: false };
  assert.equal(override(rules, 'a'), true);
  assert.equal(override(rules, 'c'), null);
  assert.equal(override(rules, 'toString'), null);
  assert.deepEqual(['a', 'b', 'c'].map((id) => overrideMode(rules, id)), ['on', 'off', 'auto']);
  assert.deepEqual(MODE_OPTIONS.map((o) => modeEnabled(o.value)), [null, true, false]);
  assert.equal(rulesCount(rules), 2);
  assert.equal(rulesCount(undefined), 0);
});

// Quickshell resolves a shell's imports only inside its own directory (one
// outside loads as qrc:/qs-blackhole and the window never opens); the QML
// test engine has no such limit, so this checks every relative import.
test('the Settings shell imports nothing outside its directory', async () => {
  const { readdirSync, readFileSync } = await import('node:fs');
  const { dirname, join, relative, resolve } = await import('node:path');
  const root = resolve(import.meta.dirname, 'ui/settings');
  const files = readdirSync(root, { recursive: true })
    .filter((name) => /\.(qml|mjs|js)$/.test(name) && !name.startsWith('tests'));
  const escapes = [];
  for (const name of files) {
    const text = readFileSync(join(root, name), 'utf8');
    for (const [, target] of text.matchAll(/(?:^import\s+"|from\s+['"])(\.{1,2}(?:\/[^'"]*)?)['"]/gm)) {
      const path = relative(root, resolve(dirname(join(root, name)), target));
      if (path.startsWith('..')) escapes.push(`${name}: ${target}`);
    }
  }
  assert.deepEqual(escapes, []);
});

// Quickshell resolves the Settings shell's own types only through its qmldir
// (the QuickTest engine also finds unlisted files beside it, so the QML tests
// pass without): a component missing there stops Settings from opening
// ("SearchField is not a type", package release 165).
test('every Settings component beside the shell is listed in its qmldir', () => {
  const dir = new URL('./ui/settings/', import.meta.url);
  const listed = new Set(readFileSync(new URL('qmldir', dir), 'utf8').split('\n')
    .map(line => line.trim().split(/\s+/).pop()).filter(file => file && file.endsWith('.qml')));
  for (const file of readdirSync(dir).filter(name => name.endsWith('.qml') && name !== 'shell.qml'))
    assert.ok(listed.has(file), `${file} is not in stacks/ui/settings/qmldir`);
});
