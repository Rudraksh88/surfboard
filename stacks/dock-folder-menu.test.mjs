import assert from 'node:assert/strict';
import test from 'node:test';
import { folderMenuItems, folderPreferenceCommand, sameFolderState } from './ui/dock/lib/folder-menu.mjs';

const pin = { id: 'stable-folder', kind: 'folder', name: 'Downloads' };
const limits = items => items.find(item => item.label === 'Maximum items').items;

test('saved preferences invalidate a retained tile even when its name and icon stay unchanged', () => {
  const old = { ...pin, folder_path: '/Downloads', stack: { view: 'fan', limit: null } };
  assert.equal(sameFolderState(old, { ...old }), true);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'grid', limit: null } }), false);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: 8 } }), false);
  assert.equal(sameFolderState(old, { ...old, folder_path: '/Documents' }), false);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: null, sort: 'modified' } }), true);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: null, sort: 'added' } }), false);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: null, reversed: true } }), false);
  assert.equal(sameFolderState(old, { ...old, stack: { view: 'fan', limit: null, reversed: false } }), true);
});

test('the direction under Sort by says what it gives, natural first', () => {
  const order = items => items.filter(item => item.radio === 'folder-order');
  const labels = stack => order(folderMenuItems({ ...pin, stack })).map(item => item.label);
  for (const sort of ['added', 'modified', 'created'])
    assert.deepEqual(labels({ sort }), ['Newest First', 'Oldest First']);
  for (const sort of ['name', 'kind'])
    assert.deepEqual(labels({ sort }), ['A to Z', 'Z to A']);
  assert.deepEqual(labels(undefined), ['Newest First', 'Oldest First']);
  const checked = stack => order(folderMenuItems({ ...pin, stack })).filter(item => item.checked).map(item => item.label);
  assert.deepEqual(checked({ sort: 'name' }), ['A to Z']);
  assert.deepEqual(checked({ sort: 'name', reversed: true }), ['Z to A']);
  // Its own group: separators on both sides.
  const items = folderMenuItems(pin);
  const first = items.findIndex(item => item.radio === 'folder-order');
  assert.equal(items[first - 1].type, 'sep');
  assert.equal(items[first + 2].type, 'sep');
  assert.deepEqual(folderPreferenceCommand('folder:order:reversed', pin).change, { setting: 'reversed', value: true });
  assert.deepEqual(folderPreferenceCommand('folder:order:natural', pin).change, { setting: 'reversed', value: false });
});

test('Sort by comes first, as macOS orders it, with Date Modified for pins without one', () => {
  const items = folderMenuItems(pin);
  const sections = items.filter(item => item.type === 'section').map(item => item.label);
  assert.deepEqual(sections, ['Sort by', 'View as']);
  const sorts = items.filter(item => item.radio === 'folder-sort');
  assert.deepEqual(sorts.map(item => item.label), ['Name', 'Date Added', 'Date Modified', 'Date Created', 'Kind']);
  assert.deepEqual(sorts.filter(item => item.checked).map(item => item.id), ['folder:sort:modified']);
  // A separator between the two radio groups.
  const view = items.findIndex(item => item.label === 'View as');
  assert.equal(items[view - 1].type, 'sep');
  const kind = folderMenuItems({ ...pin, stack: { view: 'grid', limit: null, sort: 'kind' } });
  assert.deepEqual(kind.filter(item => item.radio === 'folder-sort' && item.checked).map(item => item.label), ['Kind']);
  const unknown = folderMenuItems({ ...pin, stack: { view: 'fan', limit: null, sort: 'size' } });
  assert.deepEqual(unknown.filter(item => item.radio === 'folder-sort' && item.checked).map(item => item.label), ['Date Modified']);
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
  for (const sort of ['name', 'added', 'modified', 'created', 'kind'])
    assert.deepEqual(folderPreferenceCommand(`folder:sort:${sort}`, pin).change, { setting: 'sort', value: sort });
  for (const action of ['folder:limit:0', 'folder:limit:51', 'folder:limit:8x', 'folder:view:other', 'folder:sort:size', 'folder:sort:'])
    assert.equal(folderPreferenceCommand(action, pin), null);
  assert.equal(folderPreferenceCommand('folder:view:grid', null), null);
  assert.equal(folderPreferenceCommand('folder:view:grid', { ...pin, kind: 'app' }), null);
});
