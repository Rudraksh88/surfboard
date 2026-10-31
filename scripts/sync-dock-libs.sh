#!/usr/bin/env bash
# Copy the frontend's pure dock logic to the QML dock surface as ES modules
# (QML loads modules only from .mjs). The Svelte files stay the source until
# the WebKit dock is retired (docs/qml-dock-port.md); stacks/dock-libs.test.cjs
# fails when a copy drifts.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p stacks/ui/dock/lib
for name in dock-geometry zoom-envelope task-groups counter-badge tooltip-zones menu-session recent-requests folder-menu menu-spec thumbnail-session stack-control; do
    sed "s#from '\./\([a-z-]*\)\.js'#from './\1.mjs'#" "frontend/src/lib/$name.js" > "stacks/ui/dock/lib/$name.mjs"
done
