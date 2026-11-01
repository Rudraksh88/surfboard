import test from 'node:test';
import assert from 'node:assert/strict';
import { changedSections, settingsEqual } from './ui/settings/lib/settings-baseline.mjs';

test('settingsEqual ignores object key order but not nested values', () => {
  assert.equal(settingsEqual({ b: 2, a: { y: true } }, { a: { y: true }, b: 2 }), true);
  assert.equal(settingsEqual({ a: [1, 2] }, { a: [1, 3] }), false);
});

test('changedSections maps full settings to their sidebar owners', () => {
  const baseline = {
    dock_mode: 'floating',
    surfaces: { plate: { radius: 28 } },
    layout: { icon_size: 50 },
    behavior: { hover_delay_ms: 0 },
    thumb_single_window: false,
    window_previews: { thumbnail_width: 280 },
    recent_files: { enabled: true, app_overrides: {} },
    menus: { media_controls: true },
    stacks: { grid: { glass: null }, fan: { bend: 75 } },
  };
  const config = structuredClone(baseline);
  config.layout.icon_size = 64;
  config.recent_files.app_overrides = { app: false };
  assert.deepEqual(changedSections(config, baseline), {
    appearance: false,
    layout: true,
    behavior: false,
    previews: false,
    files: true,
    stacks: false,
    presets: true,
  });
});

test('changedSections owns the stacks group, including leaving Match dock plate', () => {
  const baseline = { stacks: { grid: { glass: null }, fan: { bend: 75 } } };
  const config = structuredClone(baseline);
  assert.equal(changedSections(config, baseline).stacks, false);
  assert.equal(changedSections(config, baseline).presets, false);
  config.stacks.grid.glass = { radius: 28 };
  assert.equal(changedSections(config, baseline).stacks, true);
  assert.equal(changedSections(config, baseline).presets, true);
});
