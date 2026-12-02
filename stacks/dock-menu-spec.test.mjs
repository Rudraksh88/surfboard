import assert from 'node:assert/strict';
import test from 'node:test';

test('folder pins offer folder actions, their name and icon, and unpin without app/window commands', () => {
  const items = appMenuItems({ kind: 'folder', id: 'downloads', name: 'Downloads', pinned: true, windows: [] });
  assert.deepEqual(items.filter(item => item.id).map(item => item.id),
    ['folder:stack', 'folder:open', 'folder:sort:name', 'folder:sort:added', 'folder:sort:modified',
      'folder:sort:created', 'folder:sort:kind', 'folder:order:natural', 'folder:order:reversed',
      'folder:view:fan', 'folder:view:grid', 'pin:rename', 'pin:icon', 'togglepin']);
  // Overrides add their resets, as on app pins; a picked file can be reloaded.
  const custom = appMenuItems({
    kind: 'folder', id: 'downloads', name: 'Inbox', pinned: true, windows: [],
    name_override: 'Inbox', icon_override: { src: 'path', value: '/home/u/inbox.svg' },
  });
  assert.deepEqual(custom.filter(item => item.id?.startsWith('pin:')).map(item => item.id),
    ['pin:rename', 'pin:icon', 'pin:reset-name', 'pin:reload-icon', 'pin:reset-icon']);
});

import {
  appMenuItems,
  desktopActionUsesLaunchFeedback,
  dockMenuItems,
  newWindowCommand,
  playerForTile,
} from './ui/dock/lib/menu-spec.mjs';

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
const allItems = (items) => items.flatMap((item) => [item, ...allItems(item.items ?? [])]);
const activateIds = (items) =>
  allItems(items).filter((item) => item.id?.startsWith('activate:')).map((item) => item.id);
const windowPages = (items) => items.filter((item) => /^Windows? \d/.test(item.label ?? ''));

function assertWindowSubmenusBounded(items, max = 12) {
  for (const item of items) {
    if (!item.items) continue;
    if (/^Windows? \d/.test(item.label ?? '')) {
      assert.ok(item.items.length <= max, `${item.label} contains ${item.items.length} rows`);
    }
    assertWindowSubmenusBounded(item.items, max);
  }
}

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
  assert.ok(items.some((i) => i.id === 'minimize' && i.label === 'Minimize'));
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
  assert.ok(items.some((i) => i.id === 'minimize' && i.label === 'Minimize All'));
  assert.ok(items.some((i) => i.id === 'close' && i.label === 'Close All'));
});

test('window list stays flat through the twelve-row page capacity', () => {
  const items = appMenuItems(group({ windows: Array.from({ length: 12 }, (_, i) => win(`${i + 1}`)) }));
  assert.equal(windowPages(items).length, 0);
  assert.deepEqual(
    ids(items).filter((id) => id.startsWith('activate:')),
    Array.from({ length: 12 }, (_, i) => `activate:${i + 1}`),
  );
});

test('thirteen windows switch to bounded native submenu pages', () => {
  const items = appMenuItems(group({ windows: Array.from({ length: 13 }, (_, i) => win(`${i + 1}`)) }));
  const pages = windowPages(items);
  assert.deepEqual(pages.map((page) => page.label), ['Windows 1–12', 'Window 13']);
  assert.deepEqual(activateIds(pages), Array.from({ length: 13 }, (_, i) => `activate:${i + 1}`));
  assertWindowSubmenusBounded(pages);
});

test('twenty-five windows paginate while bulk actions remain on the root menu', () => {
  const windows = Array.from({ length: 25 }, (_, i) => win(`${i + 1}`, { active: i === 20 }));
  const items = appMenuItems(group({ windows }));
  const pages = windowPages(items);
  assert.deepEqual(pages.map((page) => page.label), ['Windows 1–12', 'Windows 13–24', 'Window 25']);
  assert.deepEqual(activateIds(pages), Array.from({ length: 25 }, (_, i) => `activate:${i + 1}`));
  assert.equal(allItems(pages).find((item) => item.id === 'activate:21').dot, true);
  assert.ok(items.some((item) => item.id === 'minimize' && item.label === 'Minimize All'));
  assert.ok(items.some((item) => item.id === 'close' && item.label === 'Close All'));
  assertWindowSubmenusBounded(pages);
});

test('forty-eight windows produce four bounded pages with no lost activation ids', () => {
  const items = appMenuItems(group({ windows: Array.from({ length: 48 }, (_, i) => win(`${i + 1}`)) }));
  const pages = windowPages(items);
  assert.deepEqual(
    pages.map((page) => page.label),
    ['Windows 1–12', 'Windows 13–24', 'Windows 25–36', 'Windows 37–48'],
  );
  assert.deepEqual(activateIds(pages), Array.from({ length: 48 }, (_, i) => `activate:${i + 1}`));
  assertWindowSubmenusBounded(pages);
});

test('the page list recursively groups extreme window counts', () => {
  const items = appMenuItems(group({ windows: Array.from({ length: 145 }, (_, i) => win(`${i + 1}`)) }));
  const pages = windowPages(items);
  assert.deepEqual(pages.map((page) => page.label), ['Windows 1–144', 'Window 145']);
  assert.deepEqual(activateIds(pages), Array.from({ length: 145 }, (_, i) => `activate:${i + 1}`));
  assertWindowSubmenusBounded(pages);
});

test('desktop action labelled New Window replaces the built-in', () => {
  const items = appMenuItems(
    group({ desktop_actions: [{ id: 'new-window', label: 'New Window' }] }),
  );
  assert.ok(!ids(items).includes('newwindow'));
  assert.ok(ids(items).includes('desktopaction:new-window'));
});

test('Shift+click runs the New Window verb the menu offers', () => {
  assert.deepEqual(newWindowCommand(group()), { type: 'launch', app_id: 'org.example.App' });
  assert.deepEqual(
    newWindowCommand(group({ desktop_actions: [
      { id: 'private', label: 'New Private Window' },
      { id: 'new-window', label: ' new window ' },
    ] })),
    { type: 'launchaction', app_id: 'org.example.App', action: 'new-window' },
  );
  // No launch verbs, no command: Settings, window-scoped tiles, folders.
  assert.equal(newWindowCommand(group({ app_id: 'surfboard-settings-surface' })), null);
  assert.equal(newWindowCommand(group({ window_scoped: true })), null);
  assert.equal(newWindowCommand({ kind: 'folder', id: 'downloads', windows: [] }), null);
  assert.equal(newWindowCommand(null), null);
});

test('other desktop actions append after the built-in New Window', () => {
  const items = appMenuItems(
    group({
      desktop_actions: [
        { id: 'private', label: 'New Private Window', icon: 'window-new' },
      ],
    }),
  );
  const list = ids(items);
  assert.ok(list.indexOf('newwindow') < list.indexOf('desktopaction:private'));
  assert.equal(items.find((item) => item.id === 'desktopaction:private').icon, 'window-new');
});

test('stopped-app quit actions dispatch without requesting launch feedback', () => {
  assert.equal(
    desktopActionUsesLaunchFeedback({ id: 'quit', label: 'Quit' }),
    false,
  );
  assert.equal(
    desktopActionUsesLaunchFeedback({ id: 'app-exit', label: 'Quit Telegram' }),
    false,
  );
  assert.equal(
    desktopActionUsesLaunchFeedback({ id: 'opaque-command', label: 'Terminate Session' }),
    false,
  );
  assert.equal(
    desktopActionUsesLaunchFeedback({ id: 'private-window', label: 'New Private Window' }),
    true,
  );
  assert.equal(desktopActionUsesLaunchFeedback(null), false);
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

test('internal Settings task offers window controls but cannot be launched or pinned', () => {
  const items = appMenuItems(group({
    app_id: 'surfboard-settings-surface',
    name: 'Surfboard Settings',
    pinned: false,
    id: undefined,
    windows: [win('settings')],
  }));
  const list = ids(items);
  assert.ok(list.includes('minimize') && list.includes('close'));
  assert.ok(!list.includes('newwindow'));
  assert.ok(!list.includes('togglepin'));
});

test('window-scoped Plasma settings offer only controls for their exact window', () => {
  const items = appMenuItems(group({
    app_id: 'org.kde.plasmashell',
    name: 'Desktop and Wallpaper',
    pinned: false,
    id: undefined,
    window_scoped: true,
    windows: [win('wallpaper')],
  }), {
    recents: [{ uri: 'file:///tmp/wallpaper.png', label: 'wallpaper.png' }],
  });
  const list = ids(items);

  assert.ok(list.includes('minimize') && list.includes('close'));
  assert.ok(!list.includes('newwindow'));
  assert.ok(!list.includes('togglepin'));
  assert.ok(!list.some((id) => id.startsWith('recent:')));
});

test('optional provider sections honor live menu visibility settings', () => {
  const mediaHidden = appMenuItems(group(), {
    players: [player()],
    menuSettings: { media_controls: false, places_and_devices: true },
  });
  assert.ok(!ids(mediaHidden).some((id) => id.startsWith('mpris:')));

  const placesHidden = appMenuItems(fileManager(), {
    ...placesCtx,
    menuSettings: { media_controls: true, places_and_devices: false },
  });
  assert.equal(placesSub(placesHidden), undefined);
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
  assert.ok(findSub(single, 'Desktops'));

  const multi = appMenuItems(
    group({ windows: [ctlWin(), ctlWin({ uuid: 'w2' })] }),
    desktopsCtx,
  );
  assert.ok(!findSub(multi, 'More'));
  assert.ok(!findSub(multi, 'Desktops'));
});

test('More submenu reflects state and gates on capabilities', () => {
  const sub = findSub(appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx), 'More').items;
  const by = (id) => sub.find((i) => i.id === id);
  assert.equal(by('win:maximize').checked, true);
  assert.equal(by('win:fullscreen').checked, false);
  assert.ok(!by('win:move').disabled);
  assert.ok(by('win:resize').disabled);
});

test('Desktops is laid out as KWin\'s titlebar menu', () => {
  const sub = findSub(appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx), 'Desktops').items;
  assert.deepEqual(
    sub.map((i) => [i.type ?? i.id, i.label]),
    [
      ['vd:all', 'All Desktops'],
      ['sep', undefined],
      ['vd:on:d1', 'Desktop 1'],
      ['vd:on:d2', 'Desktop 2'], // unnamed -> positional fallback
      ['sep', undefined],
      ['vd:to:d1', 'Move to Desktop 1'],
      ['vd:to:d2', 'Move to Desktop 2'],
      ['sep', undefined],
      ['vd:addnew', 'Add to New Desktop'],
      ['vd:movenew', 'Move to New Desktop'],
    ],
  );
  const by = (id) => sub.find((i) => i.id === id);
  assert.equal(by('vd:all').checked, false);
  // checkboxes, one per desktop the window is on
  assert.ok(sub.filter((i) => i.id?.startsWith('vd:on:')).every((i) => i.checkable && !i.radio));
  assert.equal(by('vd:on:d1').checked, false);
  assert.equal(by('vd:on:d2').checked, true); // window is on d2
  assert.ok(sub.filter((i) => i.id?.startsWith('vd:to:')).every((i) => !i.checkable));
});

test('a window on several desktops has each of them checked', () => {
  const sub = findSub(
    appMenuItems(group({ windows: [ctlWin({ desktops: ['d1', 'd2'] })] }), desktopsCtx),
    'Desktops',
  ).items;
  assert.ok(sub.find((i) => i.id === 'vd:on:d1').checked);
  assert.ok(sub.find((i) => i.id === 'vd:on:d2').checked);
});

test('on-all-desktops window: All Desktops checked, no desktop checked', () => {
  const sub = findSub(
    appMenuItems(group({ windows: [ctlWin({ on_all_desktops: true, desktops: [] })] }), desktopsCtx),
    'Desktops',
  ).items;
  assert.equal(sub.find((i) => i.id === 'vd:all').checked, true);
  assert.ok(sub.filter((i) => i.id?.startsWith('vd:on:')).every((i) => !i.checked));
});

test('Desktops hidden without capability or desktop list', () => {
  const noCap = appMenuItems(
    group({ windows: [ctlWin({ vd_changeable: false })] }),
    desktopsCtx,
  );
  assert.ok(!findSub(noCap, 'Desktops'));
  assert.ok(findSub(noCap, 'More')); // More still there

  const noList = appMenuItems(group({ windows: [ctlWin()] }), { desktops: [] });
  assert.ok(!findSub(noList, 'Desktops'));
});

const activitiesCtx = {
  ...desktopsCtx,
  activities: [
    { id: 'a1', name: 'Default', icon: 'preferences-desktop-activities', current: true },
    { id: 'a2', name: 'Demo', icon: '', current: false },
  ],
};

test('Show in Activities follows Desktops, with the window\'s activities checked', () => {
  const items = appMenuItems(group({ windows: [ctlWin({ activities: ['a2'] })] }), activitiesCtx);
  const labels = items.filter((i) => i.items).map((i) => i.label);
  assert.deepEqual(labels.slice(labels.indexOf('Desktops'), labels.indexOf('Desktops') + 2), ['Desktops', 'Show in Activities']);
  const sub = findSub(items, 'Show in Activities').items;
  assert.deepEqual(
    sub.map((i) => [i.type ?? i.id, i.label, i.checked]),
    [
      ['act:all', 'All Activities', false],
      ['sep', undefined, undefined],
      ['act:on:a1', 'Default', false],
      ['act:on:a2', 'Demo', true],
      ['sep', undefined, undefined],
      // no move to Demo: the window is on Demo alone already
      ['act:to:a1', 'Move to Default', undefined],
    ],
  );
  assert.equal(sub.find((i) => i.id === 'act:on:a1').icon, 'preferences-desktop-activities');
  assert.equal(sub.find((i) => i.id === 'act:on:a2').icon, undefined);
  assert.ok(sub.filter((i) => i.id === 'act:all' || i.id?.startsWith('act:on:')).every((i) => i.checkable));
  assert.ok(sub.filter((i) => i.id?.startsWith('act:to:')).every((i) => !i.checkable));
});

test('a window on several activities, or all, can move to each', () => {
  const moves = (activities) =>
    findSub(appMenuItems(group({ windows: [ctlWin({ activities })] }), activitiesCtx), 'Show in Activities')
      .items.filter((i) => i.id?.startsWith('act:to:'))
      .map((i) => i.id);
  assert.deepEqual(moves(['a1', 'a2']), ['act:to:a1', 'act:to:a2']);
  assert.deepEqual(moves([]), ['act:to:a1', 'act:to:a2']);
  assert.deepEqual(moves(['a1']), ['act:to:a2']);
});

test('a window on no activity is on all of them', () => {
  const sub = findSub(appMenuItems(group({ windows: [ctlWin({ activities: [] })] }), activitiesCtx), 'Show in Activities').items;
  assert.equal(sub.find((i) => i.id === 'act:all').checked, true);
  assert.ok(sub.filter((i) => i.id?.startsWith('act:on:')).every((i) => !i.checked));
});

test('Show in Activities only with two or more running activities', () => {
  const one = { ...desktopsCtx, activities: activitiesCtx.activities.slice(0, 1) };
  assert.ok(!findSub(appMenuItems(group({ windows: [ctlWin()] }), one), 'Show in Activities'));
  assert.ok(!findSub(appMenuItems(group({ windows: [ctlWin()] }), desktopsCtx), 'Show in Activities'));
  const multi = group({ windows: [ctlWin(), ctlWin({ uuid: 'w2' })] });
  assert.ok(!findSub(appMenuItems(multi, activitiesCtx), 'Show in Activities'));
});

// --- MPRIS media controls (slice 3) ---

const player = (over = {}) => ({
  bus_name: 'org.mpris.MediaPlayer2.example',
  identity: 'Example Player',
  desktop_entry: 'org.example.App',
  pid: 4242,
  status: 'Playing',
  can_control: true,
  can_play: true,
  can_pause: true,
  can_stop: true,
  can_go_previous: true,
  can_go_next: true,
  can_quit: true,
  can_raise: true,
  ...over,
});

test('playerForTile matches DesktopEntry to app_id by case-insensitive stem', () => {
  const g = group({ app_id: 'ORG.Example.APP', windows: [] });
  // stem also strips a path and a .desktop suffix, like the plasmoid's launcher URL compare
  const p = player({ desktop_entry: '/usr/share/applications/org.example.app.desktop', pid: null });
  assert.equal(playerForTile(g, [p]), p);
  assert.equal(playerForTile(g, [player({ desktop_entry: 'org.other.App', pid: null })]), null);
});

test('playerForTile falls back to window-PID match; DesktopEntry wins over PID', () => {
  const g = group({ windows: [win('a', { pid: 4242 })] });
  const byPid = player({ desktop_entry: '', pid: 4242 });
  assert.equal(playerForTile(g, [byPid]), byPid);
  assert.equal(playerForTile(g, [player({ desktop_entry: '', pid: 999 })]), null);

  const byEntry = player({ desktop_entry: 'org.example.app', pid: null });
  assert.equal(playerForTile(g, [byPid, byEntry]), byEntry);
});

test('media section sits between the window list and New Window', () => {
  const items = appMenuItems(
    group({ windows: [win('a'), win('b')] }),
    { players: [player()] },
  );
  const list = ids(items);
  assert.ok(list.indexOf('activate:b') < list.indexOf(`mpris:next:${player().bus_name}`));
  assert.ok(list.indexOf(`mpris:next:${player().bus_name}`) < list.indexOf('newwindow'));
});

test('no matching player (or no players ctx): no media section', () => {
  assert.ok(!ids(appMenuItems(group())).some((id) => id.startsWith('mpris:')));
  const items = appMenuItems(group(), { players: [player({ desktop_entry: 'other', pid: null })] });
  assert.ok(!ids(items).some((id) => id.startsWith('mpris:')));
});

test('play-pause reflects PlaybackStatus at open and gates on CanPause/CanPlay', () => {
  const at = (p) => appMenuItems(group(), { players: [p] })
    .find((i) => i.id?.startsWith('mpris:playpause:'));
  const playing = at(player({ status: 'Playing', can_pause: false }));
  assert.equal(playing.label, 'Pause');
  assert.equal(playing.disabled, true);
  const paused = at(player({ status: 'Paused' }));
  assert.equal(paused.label, 'Play');
  assert.equal(paused.disabled, false);
});

test('Previous/Next gate on their Can* bits; Stop only present when CanStop', () => {
  const items = appMenuItems(
    group(),
    { players: [player({ can_go_previous: false, can_go_next: true, can_stop: false })] },
  );
  const bus = player().bus_name;
  assert.equal(items.find((i) => i.id === `mpris:previous:${bus}`).disabled, true);
  assert.equal(items.find((i) => i.id === `mpris:next:${bus}`).disabled, false);
  assert.ok(!ids(items).includes(`mpris:stop:${bus}`));

  const withStop = appMenuItems(group(), { players: [player()] });
  assert.ok(ids(withStop).includes(`mpris:stop:${bus}`));
});

test('CanControl=false suppresses the whole media section', () => {
  const items = appMenuItems(group(), { players: [player({ can_control: false })] });
  assert.ok(!ids(items).some((id) => id.startsWith('mpris:')));
});

// --- Places / Devices for file managers (slice 4) ---

const placesCtx = {
  places: [
    { group: 'places', label: 'Home', icon: 'user-home', uri: 'file:///home/u' },
    { group: 'places', label: 'Trash', icon: 'user-trash', uri: 'trash:/' },
    { group: 'remote', label: 'Network', icon: 'folder-network', uri: 'remote:/' },
    { group: 'devices', label: 'data', icon: 'drive-harddisk', uri: 'file:///media/data' },
  ],
};

const fileManager = (over = {}) => group({ is_file_manager: true, ...over });
const placesSub = (items) => items.find((i) => i.label === 'Places' && i.items);

test('places submenu appears only for file managers with a non-empty list', () => {
  assert.ok(placesSub(appMenuItems(fileManager(), placesCtx)));
  assert.ok(!placesSub(appMenuItems(group(), placesCtx))); // not a file manager
  assert.ok(!placesSub(appMenuItems(fileManager()))); // no places ctx
  assert.ok(!placesSub(appMenuItems(fileManager(), { places: [] })));
});

test('places submenu groups under section subtitles, keeping list order', () => {
  const sub = placesSub(appMenuItems(fileManager(), placesCtx)).items;
  const shape = sub.map((i) => i.type ?? i.id);
  assert.deepEqual(shape, [
    'section', 'place:file:///home/u', 'place:trash:/',
    'sep', 'section', 'place:remote:/',
    'sep', 'section', 'place:file:///media/data',
  ]);
  const headers = sub.filter((i) => i.type === 'section').map((i) => i.label);
  assert.deepEqual(headers, ['Places', 'Remote', 'Devices']);
  const home = sub.find((i) => i.id === 'place:file:///home/u');
  assert.equal(home.label, 'Home');
  assert.equal(home.icon, 'user-home');
});

test('empty place groups are skipped entirely', () => {
  const onlyDevices = { places: [placesCtx.places[3]] };
  const sub = placesSub(appMenuItems(fileManager(), onlyDevices)).items;
  assert.deepEqual(sub.map((i) => i.type ?? i.id), ['section', 'place:file:///media/data']);
  assert.equal(sub[0].label, 'Devices');
});

test('places sits between launch and pin management', () => {
  const items = appMenuItems(fileManager(), placesCtx);
  const at = (pred) => items.findIndex(pred);
  const placesAt = at((i) => i.label === 'Places' && i.items);
  assert.ok(at((i) => i.id === 'newwindow') < placesAt);
  assert.ok(placesAt < at((i) => i.id === 'togglepin'));
});

// --- Recent Files (slice 5) ---

const recent = (over = {}) => ({
  uri: 'file:///home/u/report.txt',
  label: 'report.txt',
  icon: 'text-x-generic',
  ...over,
});

const recentsSub = (items) =>
  items.find((i) => i.items && i.items.some((child) => child.id?.startsWith('recent:')));

test('recents submenu is absent for empty data and maps URI ids/icons', () => {
  assert.equal(recentsSub(appMenuItems(group(), { recents: [] })), undefined);
  const sub = recentsSub(appMenuItems(group(), { recents: [recent()] }));
  assert.equal(sub.label, 'Recents');
  assert.deepEqual(sub.items[0], {
    id: 'recent:file:///home/u/report.txt',
    label: 'report.txt',
    icon: 'text-x-generic',
  });
});

test('duplicate-label path detail is forwarded only when supplied', () => {
  const sub = recentsSub(
    appMenuItems(group(), {
      recents: [recent({ detail: '~/Downloads/report.txt' }), recent({ uri: 'file:///other' })],
    }),
  );
  assert.equal(sub.items[0].detail, '~/Downloads/report.txt');
  assert.equal(sub.items[1].detail, undefined);
});

test('recents sits after Places and before pin management', () => {
  const items = appMenuItems(fileManager(), { ...placesCtx, recents: [recent()] });
  const placesAt = items.findIndex((i) => i.label === 'Places' && i.items);
  const recentsAt = items.findIndex((i) => i.label === 'Recents' && i.items);
  const pinAt = items.findIndex((i) => i.id === 'togglepin');
  assert.ok(placesAt < recentsAt && recentsAt < pinAt);
});

test('dock menu reflects mode/bounce/recents/thumbnail state', () => {
  const items = dockMenuItems({
    dockMode: 'docked',
    bounceVariant: 'c',
    recentFilesEnabled: false,
    thumbSingleWindow: true,
  });
  assert.ok(items.find((i) => i.id === 'dock:mode:docked').checked);
  assert.ok(!items.find((i) => i.id === 'dock:mode:floating').checked);
  assert.ok(items.find((i) => i.id === 'dev:bounce:c').checked);
  assert.ok(!items.find((i) => i.id === 'dev:bounce:a').checked);
  assert.ok(!items.find((i) => i.id === 'dev:bounce:m').checked);
  assert.equal(items.find((i) => i.id === 'dock:recents').checked, false);
  assert.equal(items.find((i) => i.id === 'dock:thumbsingle').checked, true);
  assert.equal(items.find((i) => i.id === 'dock:settings').disabled, undefined);
});

test('dock menu keeps its user controls, settings, and developer tools in distinct groups', () => {
  const items = dockMenuItems({
    dockMode: 'floating',
    bounceVariant: 'a',
  });

  assert.deepEqual(
    items.map((item) => [item.type ?? item.id, item.label]),
    [
      ['header', 'Surfboard'],
      ['dock:addseparator', 'Add Separator'],
      ['sep:remove', 'Remove Separator'],
      ['sep', undefined],
      ['dock:recents', 'Show Recent Files'],
      ['dock:thumbsingle', 'Show Previews for Single Windows'],
      ['sep', undefined],
      ['section', 'Dock Style'],
      ['dock:mode:floating', 'Floating'],
      ['dock:mode:docked', 'Docked'],
      ['sep', undefined],
      ['section', 'Launch Animation'],
      ['dev:bounce:a', 'Bounce'],
      ['dev:bounce:c', 'Elastic'],
      ['dev:bounce:m', 'macOS'],
      ['sep', undefined],
      ['section', 'Manage'],
      ['dev:reload', 'Reload Dock UI'],
      ['dev:restart', 'Restart Surfboard'],
      ['dev:quit', 'Quit Dock'],
      ['sep', undefined],
      ['dock:settings', 'Settings…'],
    ],
  );
});

test('dock menu exposes the macOS launch bounce as its own choice', () => {
  const items = dockMenuItems({
    dockMode: 'floating',
    bounceVariant: 'm',
  });
  assert.ok(items.find((item) => item.id === 'dev:bounce:m').checked);
  assert.ok(!items.find((item) => item.id === 'dev:bounce:a').checked);
  assert.ok(!items.find((item) => item.id === 'dev:bounce:c').checked);
});

test('dock menu keeps separator actions in one flat context-aware group', () => {
  const menu = (removableSeparator) => dockMenuItems({
    dockMode: 'floating',
    bounceVariant: 'a',
    removableSeparator,
  });

  const ordinary = menu(false);
  const addAt = ordinary.findIndex((item) => item.id === 'dock:addseparator');
  const removeAt = ordinary.findIndex((item) => item.id === 'sep:remove');
  assert.equal(removeAt, addAt + 1);
  // the app-identity header leads directly into the items, macOS style
  assert.equal(ordinary[addAt - 1].type, 'header');
  assert.equal(ordinary[addAt - 1].label, 'Surfboard');
  assert.equal(ordinary[removeAt + 1].type, 'sep');
  assert.equal(ordinary[addAt].items, undefined);
  assert.equal(ordinary[removeAt].items, undefined);
  assert.equal(ordinary[removeAt].disabled, true);
  assert.equal(menu(true)[removeAt].disabled, false);
});

test('dock menu header carries the app icon when provided', () => {
  const base = { dockMode: 'floating', bounceVariant: 'a' };
  const icon = 'data:image/png;base64,AAAA';
  assert.equal(dockMenuItems({ ...base, appIcon: icon })[0].icon, icon);
  assert.equal(dockMenuItems(base)[0].icon, '');
});

test('SingleMainWindow apps say Open instead of New Window', () => {
  const single = appMenuItems(group({ single_main_window: true }));
  assert.equal(single.find((i) => i.id === 'newwindow').label, 'Open');

  const multi = appMenuItems(group());
  assert.equal(multi.find((i) => i.id === 'newwindow').label, 'New Window');

  // a desktop action named New Window still replaces the built-in untouched
  const replaced = appMenuItems(group({
    single_main_window: true,
    desktop_actions: [{ id: 'new-window', label: 'New Window' }],
  }));
  assert.equal(replaced.find((i) => i.id === 'newwindow'), undefined);
});
