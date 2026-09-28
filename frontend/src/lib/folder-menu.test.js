import assert from 'node:assert/strict';
import test from 'node:test';
import { folderMenuItems, folderPreferenceCommand, sameFolderState } from './folder-menu.js';

const pin = { id: 'stable-folder', kind: 'folder', name: 'Downloads' };
const limits = items => items.find(item => item.label === 'Maximum items').items;

test('saved preferences invalidate a retained tile even when its name and icon stay unchanged', () => {
  const old = { ...pin, folder_path: '/Downloads', stack: { view: 'fan', limit: null } };
  assert.equal(sameFolderState(old, { ...old }), true);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'grid', limit: null } }), false);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: 8 } }), false);
  assert.equal(sameFolderState(old, { ...old, folder_path: '/Documents' }), false);
});

test('View as is a native section with exclusive choices and view-aware defaults', () => {
  const fan = folderMenuItems(pin);
  assert.ok(fan.some(item => item.type === 'section' && item.label === 'View as'));
  assert.deepEqual(fan.filter(item => item.radio === 'folder-view' && item.checked).map(item => item.label), ['Fan']);
  assert.equal(limits(fan)[0].label, 'Default (8)');
  const grid = folderMenuItems({ ...pin, stack: { view: 'grid', limit: 12 } });
  assert.equal(grid.find(item => item.id === 'folder:stack').label, 'Open Grid');
  assert.deepEqual(grid.filter(item => item.radio === 'folder-view' && item.checked).map(item => item.label), ['Grid']);
  assert.equal(limits(grid)[0].label, 'Default (50)');
  assert.deepEqual(limits(grid).filter(item => item.checked).map(item => item.label), ['12']);
});

test('Default names the configured count for the view', () => {
  const defaults = { fan_limit: 12, grid_limit: 30 };
  assert.equal(limits(folderMenuItems(pin, defaults))[0].label, 'Default (12)');
  assert.equal(limits(folderMenuItems({ ...pin, stack: { view: 'grid', limit: null } }, defaults))[0].label, 'Default (30)');
});

test('preference dispatch requires a live folder id and rejects invalid menu values', () => {
  assert.deepEqual(folderPreferenceCommand('folder:view:grid', pin), {
    type: 'stacksettings', id: pin.id, change: { setting: 'view', value: 'grid' },
  });
  assert.deepEqual(folderPreferenceCommand('folder:limit:default', pin).change, { setting: 'limit', value: null });
  assert.equal(folderPreferenceCommand('folder:limit:50', pin).change.value, 50);
  for (const action of ['folder:limit:0', 'folder:limit:51', 'folder:limit:8x', 'folder:view:other'])
    assert.equal(folderPreferenceCommand(action, pin), null);
  assert.equal(folderPreferenceCommand('folder:view:grid', null), null);
  assert.equal(folderPreferenceCommand('folder:view:grid', { ...pin, kind: 'app' }), null);
});
