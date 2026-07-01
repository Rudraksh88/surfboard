#!/usr/bin/env bash
# Install the .desktop file that grants svelte-dock access to KWin's
# restricted org_kde_plasma_window_management protocol.
#
# KWin 6.x hides that protocol from every client whose installed .desktop does
# not declare it via X-KDE-Wayland-Interfaces, matched by the .desktop's Exec=
# canonical path == the client's /proc/PID/exe. Without this, the dock sees no
# windows. Re-run after switching between debug/release builds (the path changes).

set -euo pipefail

profile="${1:-debug}"
bin="$(readlink -f "$(dirname "$0")/../target/${profile}/svelte-dock")"

if [[ ! -x "$bin" ]]; then
  echo "error: binary not found at $bin (build the '$profile' profile first)" >&2
  exit 1
fi

dest="${XDG_DATA_HOME:-$HOME/.local/share}/applications/svelte-dock.desktop"
mkdir -p "$(dirname "$dest")"
cat > "$dest" <<EOF
[Desktop Entry]
Type=Application
Name=Svelte Dock
Exec=$bin
Icon=user-desktop
NoDisplay=true
X-KDE-Wayland-Interfaces=org_kde_plasma_window_management
EOF

echo "installed $dest -> Exec=$bin"
kbuildsycoca6 >/dev/null 2>&1 || true
echo "refreshed KService cache"
echo "verify: $bin --check-wm"
