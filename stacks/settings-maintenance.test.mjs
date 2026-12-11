import assert from 'node:assert/strict';
import test from 'node:test';

import { diagnosticsText, settingsContract, statusRows } from './ui/settings/lib/diagnostics.mjs';
import {
  buildLine,
  buildTag,
  statusHint,
  statusTitle,
  updateCommand,
  updateFootnote,
  versionText,
} from './ui/settings/lib/updates.mjs';

const WORDS = {
  months: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sept', 'Oct', 'Nov', 'Dec'],
  days: ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'],
  dayFirst: true,
};

test('status rows are plain; an error keeps the host\'s message', () => {
  const rows = statusRows(null);
  assert.deepEqual(rows.map((row) => [row.label, row.detail, row.status]), [
    ['Blur preview', 'Checking…', 'wait'],
    ['Blur saved to KWin', 'Checking…', 'wait'],
    ['Window preview helper', 'Missing', 'wait'],
  ]);
  const live = statusRows({
    live_preview: { state: 'ready', detail: 'The loaded Better Blur effect accepted the live dock SDF contract.' },
    durable_sync: { state: 'error', detail: 'kwriteconfig6 exited with 1' },
    settings_surface_mask: true,
    thumbnail_renderer: true,
  });
  assert.deepEqual(live[0], { label: 'Blur preview', hint: 'Blur follows your edits as you make them', detail: 'Working', status: 'ok' });
  assert.deepEqual(live[1], { label: 'Blur saved to KWin', hint: 'kwriteconfig6 exited with 1', detail: 'Not working', status: 'error' });
  assert.deepEqual(live[2].detail, 'Installed');
  assert.equal(statusRows({ durable_sync: { state: 'error', detail: '' } })[1].hint,
    'KWin keeps these blur settings after a restart');
});

test('diagnostics keep the page\'s keys, order and the window\'s own size', () => {
  const snapshot = {
    revision: 7,
    config: { dock_mode: 'floating', layout: { icon_size: 60 }, behavior: {}, window_previews: {}, menus: {}, recent_files: {}, surfaces: {} },
    surface_contract: { plate: { cubic_k: 0.757 }, settings: { cubic_k: 0.55, width: 903, height: 995, radius: 20 }, tooltip: {} },
  };
  const contract = settingsContract(snapshot, 946, 988);
  assert.deepEqual(contract, { cubic_k: 0.55, width: 946, height: 988, radius: 20 });
  const runtime = { thumbnail_renderer: true };
  const parsed = JSON.parse(diagnosticsText(snapshot, runtime, contract, '2026-11-03T00:00:00.000Z'));
  assert.deepEqual(Object.keys(parsed), ['generated_at', 'revision', 'runtime', 'surface_contract', 'dock_mode',
    'layout', 'behavior', 'window_previews', 'menus', 'recent_files']);
  assert.deepEqual(Object.keys(parsed.surface_contract), ['plate', 'settings', 'tooltip']);
  assert.equal(parsed.surface_contract.settings.width, 946);
  assert.equal(parsed.revision, 7);
  assert.match(diagnosticsText(snapshot, runtime, contract, 'x'), /^{\n {2}"generated_at": "x",\n/);
  assert.deepEqual(settingsContract(null, 900, 650), { width: 900, height: 650 });
  assert.equal(JSON.parse(diagnosticsText({}, null, {}, 'x')).runtime, null);
});

test('the update text follows the probe; pacman is the default command', () => {
  assert.equal(updateCommand(null), 'git pull && cd packaging && makepkg -fi');
  assert.equal(updateCommand({ install: 'source' }), 'git pull && cargo build --release && scripts/install-desktop.sh release');
  assert.equal(updateCommand({ install: 'other' }), 'git pull && cd packaging && makepkg -fi');
  // scripts/install.sh: its default prefix bare, another one passed on
  assert.equal(updateCommand({ install: 'script', prefix: '/usr/local' }), 'git pull && scripts/install.sh');
  assert.equal(updateCommand({ install: 'script', prefix: null }), 'git pull && scripts/install.sh');
  assert.equal(updateCommand({ install: 'script', prefix: '/home/ana/.local' }),
    'git pull && scripts/install.sh --prefix /home/ana/.local');
  assert.equal(updateCommand({ install: 'script', prefix: "/opt/my dock's" }),
    "git pull && scripts/install.sh --prefix '/opt/my dock'\\''s'");
  assert.equal(statusTitle(null), 'Checking build status…');
  assert.equal(statusHint(null), 'Comparing the running build with the source tree');
  const source = { head_hash: '50cc8c3', head_subject: 'Keep it', dirty: true, build_behind: false };
  const status = { version: '0.1.0', profile: 'release', install: 'pacman', built_ms: new Date(2026, 10, 3, 9, 5).getTime(), source };
  assert.equal(statusTitle(status), "You're up to date");
  assert.equal(statusHint(status), 'Surfboard 0.1.0 · source at 50cc8c3 · uncommitted changes');
  const behind = Object.assign({}, status, { source: Object.assign({}, source, { build_behind: true, dirty: false }) });
  assert.equal(statusTitle(behind), 'Update available from source');
  assert.equal(statusHint(behind), 'Source is at 50cc8c3 · Keep it');
  const none = Object.assign({}, status, { source: null });
  assert.equal(statusTitle(none), 'Built from source');
  assert.equal(statusHint(none), 'No source tree on this machine — update manually');
  assert.equal(buildLine(null, WORDS), '…');
  assert.equal(buildLine(status, WORDS), 'release · built 3 Nov, 09:05');
  assert.equal(buildLine(Object.assign({}, status, { built_ms: null }), WORDS), 'release · built unknown');
  assert.equal(versionText(null), 'Version …');
  assert.equal(versionText(status), 'Version 0.1.0');
  assert.equal(buildTag(status), 'Stable');
  assert.equal(buildTag({ profile: 'debug' }), 'Dev build');
  assert.match(updateFootnote(null), /rebuilds the package and installs it from your terminal\.$/);
  assert.match(updateFootnote({ install: 'source' }), /re-wires its desktop entries from your terminal\.$/);
  assert.match(updateFootnote({ install: 'script' }), /rebuilds the checkout and installs it from your terminal\.$/);
});

test('an AUR build updates through the AUR helper, never a source tree', () => {
  const aur = { version: '0.1.0', profile: 'release', install: 'aur', package: 'surfboard-git', built_ms: 0, source: null };
  assert.equal(updateCommand(aur), 'yay -S surfboard-git');
  assert.equal(updateCommand(Object.assign({}, aur, { package: null })), 'yay -S surfboard');
  assert.equal(statusTitle(aur), 'Installed from the AUR');
  assert.equal(statusHint(aur), 'Surfboard 0.1.0 · surfboard-git');
  assert.match(updateFootnote(aur), /^The dock never checks the AUR/);
});
