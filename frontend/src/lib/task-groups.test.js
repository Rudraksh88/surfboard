import assert from 'node:assert/strict';
import test from 'node:test';

import { buildTaskGroups } from './task-groups.js';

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

test('unmatched and stale assignments remain visible by app id', () => {
  const tasks = [{
    uuid: 'window-1',
    app_id: 'org.example.Host',
    title: 'Host',
    matched_pin_id: 'removed-pin',
  }];
  const groups = buildTaskGroups(tasks, [], {
    'org.example.Host': { name: 'Host App', icon: 'icon-data' },
  });
  assert.equal(groups.length, 1);
  assert.equal(groups[0].pinned, false);
  assert.equal(groups[0].name, 'Host App');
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
