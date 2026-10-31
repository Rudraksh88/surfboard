import assert from 'node:assert/strict';
import test from 'node:test';

test('folder pins keep stable identity and cannot claim running windows', () => {
  const folder = { id: 'folder-pin', kind: 'folder', name: 'Downloads', app_id: 'org.kde.dolphin' };
  const task = { uuid: 'dolphin-window', app_id: 'org.kde.dolphin', matched_pin_id: folder.id };
  const groups = buildTaskGroups([task], [folder], {});
  assert.equal(groups.length, 2);
  assert.equal(groups[0].id, folder.id);
  assert.equal(groups[0].kind, 'folder');
  assert.deepEqual(groups[0].windows, []);
  assert.deepEqual(groups[1].windows, [task]);
});

import {
  buildTaskGroups,
  launchSatisfiedByRunningSibling,
  tasksOnCurrentDesktop,
} from './ui/dock/lib/task-groups.mjs';

const pin = (id, appId) => ({
  id,
  kind: 'app',
  app_id: appId,
  name: appId,
  icon: null,
  launch_timeout_ms: 15_000,
});

test('custom-matched host windows bind to the owning pin', () => {
  const pins = [pin('vim-pin', 'org.vim.Vim')];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'com.mitchellh.ghostty',
    title: 'README - Vim',
    matched_pin_id: 'vim-pin',
  }];
  const groups = buildTaskGroups(tasks, pins, {});
  assert.equal(groups.length, 1);
  assert.equal(groups[0].app_id, 'org.vim.Vim');
  assert.deepEqual(groups[0].windows, tasks);
});

test('pinned app groups preserve desktop actions for the context menu', () => {
  const pins = [{
    ...pin('browser-pin', 'org.example.Browser'),
    desktop_actions: [{ id: 'private-window', label: 'New Private Window' }],
  }];
  const groups = buildTaskGroups([], pins, {});
  assert.deepEqual(groups[0].desktop_actions, pins[0].desktop_actions);
});

test('unmatched and stale assignments remain visible by app id', () => {
  const desktopActions = [{ id: 'compose', label: 'Compose' }];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'org.example.Host',
    title: 'Host',
    matched_pin_id: 'removed-pin',
  }];
  const groups = buildTaskGroups(tasks, [], {
    'org.example.Host': { name: 'Host App', icon: 'icon-data', desktop_actions: desktopActions },
  });
  assert.equal(groups.length, 1);
  assert.equal(groups[0].pinned, false);
  assert.equal(groups[0].name, 'Host App');
  assert.deepEqual(groups[0].desktop_actions, desktopActions);
});

// The pins-before-tasks bridge frame right after pinning a running app: the
// pin already exists but the window still carries matched_pin_id null. The
// window must fold into the pin — a second group with the same app_id is a
// duplicate render key, which kills the keyed each (frozen dock).
test('null-matched window folds into a same-app-id pin (no duplicate app_id groups)', () => {
  const pins = [pin('dolphin-pin', 'org.kde.dolphin')];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'org.kde.dolphin',
    title: 'Dolphin',
    matched_pin_id: null,
  }];
  const groups = buildTaskGroups(tasks, pins, {});
  assert.equal(groups.length, 1);
  assert.equal(groups[0].pinned, true);
  assert.deepEqual(groups[0].windows, tasks);
});

test('stale matched_pin_id of a removed pin falls back to a surviving same-app-id pin', () => {
  const pins = [pin('new-pin', 'org.kde.dolphin')];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'org.kde.dolphin',
    title: 'Dolphin',
    matched_pin_id: 'old-pin',
  }];
  const groups = buildTaskGroups(tasks, pins, {});
  assert.equal(groups.length, 1);
  assert.equal(groups[0].id, 'new-pin');
  assert.deepEqual(groups[0].windows, tasks);
});

test('explicit match specs do not fall back to app-id on null assignment', () => {
  const pins = [{
    ...pin('terminal-pin', 'com.mitchellh.ghostty'),
    match_spec: {
      rules: [{ field: 'command', op: 'contains', value: ' -e vim' }],
      mode: 'all',
      priority: 10,
      launch_timeout_ms: 15_000,
    },
  }];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'com.mitchellh.ghostty',
    title: 'Shell',
    matched_pin_id: null,
  }];
  const groups = buildTaskGroups(tasks, pins, {});
  assert.equal(groups.length, 2);
  assert.equal(groups[0].pinned, true);
  assert.deepEqual(groups[0].windows, []);
  assert.equal(groups[1].pinned, false);
  assert.deepEqual(groups[1].windows, tasks);
});

test('a sibling custom-match pin settles launch feedback for the same app', () => {
  const dolphin = pin('dolphin-pin', 'org.kde.dolphin');
  const trash = {
    ...pin('trash-pin', 'trash'),
    match_spec: {
      rules: [{ field: 'title', op: 'eq', value: 'trash:/ — Dolphin' }],
      mode: 'all',
      priority: 10,
      launch_timeout_ms: 15_000,
    },
  };
  const task = {
    uuid: 'trash-window',
    app_id: 'org.kde.dolphin',
    title: 'trash:/ — Dolphin',
    matched_pin_id: 'trash-pin',
  };
  const groups = buildTaskGroups([task], [dolphin, trash], {});

  assert.equal(groups[0].id, 'dolphin-pin');
  assert.equal(groups[0].windows.length, 0);
  assert.equal(groups[1].id, 'trash-pin');
  assert.equal(groups[1].windows.length, 1);
  assert.equal(launchSatisfiedByRunningSibling(groups[0], groups), true);
  assert.equal(launchSatisfiedByRunningSibling(groups[1], groups), false);
});

test('a safe desktop-entry executable alias settles KCM launch feedback', () => {
  const bluetooth = {
    ...pin('bluetooth-pin', 'kcm_bluetooth'),
    launch_exec: 'systemsettings',
  };
  const settings = pin('settings-pin', 'systemsettings');
  const task = {
    uuid: 'settings-window',
    app_id: 'systemsettings',
    title: 'Bluetooth — System Settings',
    process_name: 'systemsettings',
    executable: '/usr/bin/systemsettings',
    matched_pin_id: 'settings-pin',
  };
  const groups = buildTaskGroups([task], [bluetooth, settings], {});

  assert.equal(groups[0].windows.length, 0);
  assert.equal(groups[1].windows.length, 1);
  assert.equal(launchSatisfiedByRunningSibling(groups[0], groups), true);

  // A PWA's unsafe shared host executable is omitted by the native metadata,
  // so an existing generic browser window cannot settle its launch early.
  const linear = pin('linear-pin', 'brave-linear');
  const browser = {
    ...pin('browser-pin', 'brave-browser'),
    windows: [{ app_id: 'brave-browser', executable: '/opt/brave-bin/brave' }],
  };
  assert.equal(launchSatisfiedByRunningSibling(linear, [linear, browser]), false);
});

test('ordinary apps never emit two groups with the same app_id', () => {
  const pins = [pin('dolphin-pin', 'org.kde.dolphin')];
  const tasks = [
    { uuid: 'w1', app_id: 'org.kde.dolphin', title: 'A', matched_pin_id: 'dolphin-pin' },
    { uuid: 'w2', app_id: 'org.kde.dolphin', title: 'B', matched_pin_id: null },
  ];
  const groups = buildTaskGroups(tasks, pins, {});
  const appIds = groups.filter((g) => g.app_id).map((g) => g.app_id);
  assert.equal(new Set(appIds).size, appIds.length);
  assert.equal(groups[0].windows.length, 2);
});

test('unmatched Plasma configuration windows get separate title-labelled tiles', () => {
  const tasks = [
    {
      uuid: 'wallpaper-window',
      app_id: 'org.kde.plasmashell',
      title: 'Desktop and Wallpaper',
      matched_pin_id: null,
    },
    {
      uuid: 'clock-window',
      app_id: 'org.kde.plasmashell',
      title: 'Digital Clock Settings',
      matched_pin_id: null,
    },
  ];
  const meta = {
    'org.kde.plasmashell': { name: 'Plasma', icon: 'plasma-icon' },
  };
  const groups = buildTaskGroups(tasks, [], meta);

  assert.equal(groups.length, 2);
  assert.deepEqual(groups.map((group) => group.name), [
    'Desktop and Wallpaper',
    'Digital Clock Settings',
  ]);
  assert.deepEqual(groups.map((group) => group.render_key), [
    'window:wallpaper-window',
    'window:clock-window',
  ]);
  assert.ok(groups.every((group) => group.window_scoped && group.icon === 'plasma-icon'));
  assert.deepEqual(groups.map((group) => group.windows), [[tasks[0]], [tasks[1]]]);
});

test('an explicitly pinned Plasma shell keeps normal app grouping', () => {
  const plasmaPin = pin('plasma-pin', 'org.kde.plasmashell');
  const tasks = [
    { uuid: 'one', app_id: 'org.kde.plasmashell', title: 'One', matched_pin_id: 'plasma-pin' },
    { uuid: 'two', app_id: 'org.kde.plasmashell', title: 'Two', matched_pin_id: 'plasma-pin' },
  ];
  const groups = buildTaskGroups(tasks, [plasmaPin], {});

  assert.equal(groups.length, 1);
  assert.equal(groups[0].window_scoped, undefined);
  assert.deepEqual(groups[0].windows, tasks);
});

test('missing assignment field falls back to legacy app-id matching', () => {
  const pins = [pin('browser-pin', 'org.example.Browser')];
  const tasks = [{
    uuid: 'window-1',
    app_id: 'org.example.Browser',
    title: 'Browser',
  }];
  const groups = buildTaskGroups(tasks, pins, {});
  assert.deepEqual(groups[0].windows, tasks);
});

// --- per-desktop window filter -------------------------------------------

const win = (uuid, desktops, extra = {}) => ({
  uuid,
  app_id: 'org.example.App',
  title: uuid,
  on_all_desktops: false,
  desktops,
  ...extra,
});

test('filter keeps only windows on the current desktop', () => {
  const tasks = [win('w1', ['vd-1']), win('w2', ['vd-2']), win('w3', ['vd-1', 'vd-2'])];
  const visible = tasksOnCurrentDesktop(tasks, 'vd-1');
  assert.deepEqual(visible.map((w) => w.uuid), ['w1', 'w3']);
});

test('filter keeps on-all-desktops and empty-membership windows everywhere', () => {
  const tasks = [win('w1', ['vd-2'], { on_all_desktops: true }), win('w2', [])];
  assert.equal(tasksOnCurrentDesktop(tasks, 'vd-1'), tasks);
});

test('filter fails open without a known current desktop', () => {
  const tasks = [win('w1', ['vd-2'])];
  assert.equal(tasksOnCurrentDesktop(tasks, null), tasks);
  assert.equal(tasksOnCurrentDesktop(tasks, undefined), tasks);
});

test('filter preserves array identity when nothing is filtered', () => {
  const tasks = [win('w1', ['vd-1'])];
  assert.equal(tasksOnCurrentDesktop(tasks, 'vd-1'), tasks);
});

test('filtered tasks still fold into their pin (pinned tile stays, empty)', () => {
  const pins = [pin('app-pin', 'org.example.App')];
  const tasks = [win('w1', ['vd-2'], { matched_pin_id: 'app-pin' })];
  const groups = buildTaskGroups(tasksOnCurrentDesktop(tasks, 'vd-1'), pins, {});
  assert.equal(groups.length, 1);
  assert.equal(groups[0].pinned, true);
  assert.deepEqual(groups[0].windows, []);
});

test('unpinned group whose windows are all elsewhere disappears entirely', () => {
  const tasks = [win('w1', ['vd-2'])];
  const groups = buildTaskGroups(tasksOnCurrentDesktop(tasks, 'vd-1'), [], {});
  assert.equal(groups.length, 0);
});
