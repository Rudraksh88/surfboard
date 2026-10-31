// The QML dock surface's copies of the frontend's pure logic must match their
// sources (scripts/sync-dock-libs.sh writes them).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
for (const name of [
  'dock-geometry', 'zoom-envelope', 'task-groups', 'counter-badge', 'tooltip-zones', 'menu-session', 'recent-requests', 'folder-menu', 'menu-spec', 'thumbnail-session', 'stack-control',
]) {
  test(`${name}.mjs matches frontend/src/lib/${name}.js`, () => {
    const source = fs.readFileSync(path.join(root, 'frontend/src/lib', `${name}.js`), 'utf8');
    const copy = fs.readFileSync(path.join(root, 'stacks/ui/dock/lib', `${name}.mjs`), 'utf8');
    assert.strictEqual(copy, source.replace(/from '\.\/([a-z-]+)\.js'/g, "from './$1.mjs'"),
      'out of date: run scripts/sync-dock-libs.sh');
  });
}
