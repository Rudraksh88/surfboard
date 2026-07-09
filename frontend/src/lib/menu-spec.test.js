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

test('close action is disabled only when no window is closeable', () => {
  const blocked = appMenuItems(group({ windows: [win('a', { closeable: false })] }));
  assert.equal(blocked.find((i) => i.id === 'close').disabled, true);

  const mixed = appMenuItems(
    group({ windows: [win('a', { closeable: false }), win('b', { closeable: true })] }),
  );
  assert.equal(mixed.find((i) => i.id === 'close').disabled, false);
});

test('bulk minimize is disabled only when no window is minimizable', () => {
  const blocked = appMenuItems(group({ windows: [win('a', { minimizable: false })] }));
  assert.equal(blocked.find((i) => i.id === 'minimize').disabled, true);

  const mixed = appMenuItems(
    group({ windows: [win('a', { minimizable: false }), win('b', { minimizable: true })] }),
  );
  assert.equal(mixed.find((i) => i.id === 'minimize').disabled, false);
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

// --- window controls + move to desktop (slice 2) ---

const ctlWin = (over = {}) => ({
  uuid: 'w1',
  title: 'W',
  active: true,
  minimized: false,
  maximized: true,
  fullscreen: false,
  keep_above: false,
  keep_below: false,
  on_all_desktops: false,
  minimizable: true,
  maximizable: true,
  fullscreenable: true,
  movable: true,
  resizable: false,
  vd_changeable: true,
  desktops: ['d2'],
  ...over,
});

const desktopsCtx = {
  desktops: [
    { id: 'd1', name: 'Desktop 1', position: 0, current: true },
    { id: 'd2', name: '', position: 1, current: false },
  ],
};

const findSub = (items, label) => items.find((i) => i.label === label && i.items);

test('window controls appear only for single-window tiles', () => {
  const single = appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx);
  assert.ok(findSub(single, 'More'));
  assert.ok(findSub(single, 'Move to Desktop'));

  const multi = appMenuItems(
    group({ windows: [ctlWin(), ctlWin({ uuid: 'w2' })] }),
    desktopsCtx,
  );
  assert.ok(!findSub(multi, 'More'));
  assert.ok(!findSub(multi, 'Move to Desktop'));
});

test('More submenu reflects state and gates on capabilities', () => {
  const sub = findSub(appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx), 'More').items;
  const by = (id) => sub.find((i) => i.id === id);
  assert.equal(by('win:maximize').checked, true);
  assert.equal(by('win:fullscreen').checked, false);
  assert.ok(!by('win:move').disabled);
  assert.ok(by('win:resize').disabled);
});

test('Move to Desktop lists desktops with the current one radioed', () => {
  const sub = findSub(
    appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx),
    'Move to Desktop',
  ).items;
  const by = (id) => sub.find((i) => i.id === id);
  assert.equal(by('vd:all').checked, false);
  assert.equal(by('vd:d1').checked, false);
  assert.equal(by('vd:d2').checked, true); // window is on d2
  assert.equal(by('vd:d2').label, 'Desktop 2'); // unnamed -> positional fallback
  assert.ok(by('vd:new'));
});

test('on-all-desktops window: All Desktops checked, no per-desktop radio checked', () => {
  const sub = findSub(
    appMenuItems(group({ windows: [ctlWin({ on_all_desktops: true, desktops: [] })] }), desktopsCtx),
    'Move to Desktop',
  ).items;
  assert.equal(sub.find((i) => i.id === 'vd:all').checked, true);
  assert.ok(sub.filter((i) => i.radio === 'vd').every((i) => !i.checked));
});

test('Move to Desktop hidden without capability or desktop list', () => {
  const noCap = appMenuItems(
    group({ windows: [ctlWin({ vd_changeable: false })] }),
    desktopsCtx,
  );
  assert.ok(!findSub(noCap, 'Move to Desktop'));
  assert.ok(findSub(noCap, 'More')); // More still there

  const noList = appMenuItems(group({ windows: [ctlWin()] }), { desktops: [] });
  assert.ok(!findSub(noList, 'Move to Desktop'));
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
