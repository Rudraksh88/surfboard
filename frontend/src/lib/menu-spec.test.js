import assert from 'node:assert/strict';
import test from 'node:test';

import { appMenuItems, dockMenuItems, separatorMenuItems } from './menu-spec.js';

const group = (over = {}) => ({
  id: 'pin-1',
  kind: 'app',
  app_id: 'org.example.App',
  name: 'App',
  icon: null,
  windows: [],
  pinned: true,
  name_override: null,
  icon_override: null,
  desktop_actions: [],
  ...over,
});

const win = (uuid, over = {}) => ({ uuid, title: `w-${uuid}`, active: false, ...over });

const ids = (items) => items.filter((i) => i.id).map((i) => i.id);
const sepCount = (items) => items.filter((i) => i.type === 'sep').length;

test('header first; sections separated; no leading/trailing/double separators', () => {
  const items = appMenuItems(group({ windows: [win('a'), win('b', { active: true })] }));
  assert.equal(items[0].type, 'header');
  assert.notEqual(items[1].type, 'sep');
  assert.notEqual(items.at(-1).type, 'sep');
  for (let i = 1; i < items.length; i++) {
    assert.ok(!(items[i].type === 'sep' && items[i - 1].type === 'sep'), 'double separator');
  }
  // windows | launch | pin | bulk = 4 sections -> 3 separators
  assert.equal(sepCount(items), 3);
});

test('single window: no activate list, bulk uses Close', () => {
  const items = appMenuItems(group({ windows: [win('a')] }));
  assert.ok(!ids(items).some((id) => id.startsWith('activate:')));
  assert.ok(items.some((i) => i.id === 'close' && i.label === 'Close'));
});

test('multi-window: activate entries with active dot, Close All', () => {
  const items = appMenuItems(group({ windows: [win('a'), win('b', { active: true })] }));
  assert.deepEqual(
    ids(items).filter((id) => id.startsWith('activate:')),
    ['activate:a', 'activate:b'],
  );
  assert.ok(items.find((i) => i.id === 'activate:b').dot);
  assert.ok(items.some((i) => i.id === 'close' && i.label === 'Close All'));
});

test('desktop action labelled New Window replaces the built-in', () => {
  const items = appMenuItems(
    group({ desktop_actions: [{ id: 'new-window', label: 'New Window' }] }),
  );
  assert.ok(!ids(items).includes('newwindow'));
  assert.ok(ids(items).includes('desktopaction:new-window'));
});

test('other desktop actions append after the built-in New Window', () => {
  const items = appMenuItems(
    group({ desktop_actions: [{ id: 'private', label: 'New Private Window' }] }),
  );
  const list = ids(items);
  assert.ok(list.indexOf('newwindow') < list.indexOf('desktopaction:private'));
});

test('pin overrides gate their reset/reload entries', () => {
  const bare = ids(appMenuItems(group()));
  assert.ok(bare.includes('pin:rename') && bare.includes('pin:icon'));
  assert.ok(!bare.includes('pin:reset-name') && !bare.includes('pin:reset-icon'));

  const overridden = ids(
    appMenuItems(
      group({ name_override: 'Custom', icon_override: { src: 'theme', value: 'firefox' } }),
    ),
  );
  assert.ok(overridden.includes('pin:reset-name'));
  assert.ok(overridden.includes('pin:reload-icon'));
  assert.ok(overridden.includes('pin:reset-icon'));

  // data-URL icons cannot be re-read from a source: no reload entry
  const dataUrl = ids(
    appMenuItems(group({ icon_override: { src: 'dataurl', value: 'data:image/png;base64,x' } })),
  );
  assert.ok(!dataUrl.includes('pin:reload-icon'));
  assert.ok(dataUrl.includes('pin:reset-icon'));
});

test('unpinned running app: pin section offers Pin to Dock, no presentation items', () => {
  const items = appMenuItems(group({ pinned: false, id: undefined, windows: [win('a')] }));
  const entry = items.find((i) => i.id === 'togglepin');
  assert.equal(entry.label, 'Pin to Dock');
  assert.ok(!ids(items).includes('pin:rename'));
});

test('non-app pinned tile (future kinds): presentation without launch/bulk', () => {
  const items = appMenuItems(group({ app_id: undefined, windows: [] }));
  const list = ids(items);
  assert.ok(list.includes('pin:rename'));
  assert.ok(!list.includes('newwindow') && !list.includes('togglepin'));
  assert.ok(!list.includes('close'));
});

test('dock menu reflects mode/debug/bounce state', () => {
  const items = dockMenuItems({ dockMode: 'docked', debug: true, bounceVariant: 'c' });
  assert.ok(items.find((i) => i.id === 'dock:mode:docked').checked);
  assert.ok(!items.find((i) => i.id === 'dock:mode:floating').checked);
  assert.ok(items.find((i) => i.id === 'dev:debug').checked);
  assert.ok(items.find((i) => i.id === 'dev:bounce:c').checked);
  assert.ok(!items.find((i) => i.id === 'dev:bounce:a').checked);
});

test('separator menu is the single remove entry', () => {
  assert.deepEqual(separatorMenuItems(), [{ id: 'sep:remove', label: 'Remove separator' }]);
});
