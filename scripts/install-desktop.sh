#!/usr/bin/env bash
# Install the .desktop files that grant the dock's processes access to KWin's
# restricted Wayland protocols.
#
# KWin 6.x hides such a protocol from every client whose installed .desktop does
# not declare it via X-KDE-Wayland-Interfaces, matched by the .desktop's Exec=
# canonical path == the client's /proc/PID/exe. Two grants are installed:
#   - svelte-dock            -> org_kde_plasma_window_management (task tracking;
#                               without it the dock sees no windows)
#   - svelte-dock-thumbnailer -> zkde_screencast_unstable_v1 (live window
#                               thumbnails; without it the hover popup silently
#                               disables itself and the dock runs as before)
# Re-run after switching between debug/release builds (the paths change).

set -euo pipefail

profile="${1:-debug}"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$apps"

install_entry() { # name, interfaces, required(0/1)
  local name="$1" interfaces="$2" required="$3"
  local bin
  bin="$(readlink -f "$(dirname "$0")/../target/${profile}/${name}")" || bin=""
  if [[ -z "$bin" || ! -x "$bin" ]]; then
    if [[ "$required" == 1 ]]; then
      echo "error: binary not found at target/${profile}/${name} (build the '$profile' profile first)" >&2
      exit 1
    fi
    echo "skipped $name (binary not built; its feature stays disabled)"
    return
  fi
  cat > "$apps/$name.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$name
Exec=$bin
Icon=user-desktop
NoDisplay=true
X-KDE-Wayland-Interfaces=$interfaces
EOF
  echo "installed $apps/$name.desktop -> Exec=$bin"
}

install_entry svelte-dock org_kde_plasma_window_management 1
install_entry svelte-dock-thumbnailer zkde_screencast_unstable_v1 0

kbuildsycoca6 >/dev/null 2>&1 || true
echo "refreshed KService cache"
echo "verify: target/${profile}/svelte-dock --check-wm"
echo "verify thumbnails: copy a uuid from --check-wm, then run:"
echo "  target/${profile}/svelte-dock-thumbnailer --check-cast <uuid>"
