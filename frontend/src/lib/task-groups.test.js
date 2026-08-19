import assert from 'node:assert/strict';
import test from 'node:test';

import { buildTaskGroups, tasksOnCurrentDesktop } from './task-groups.js';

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

test('never emits two groups with the same app_id', () => {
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
