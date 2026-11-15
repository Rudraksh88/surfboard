#!/usr/bin/env bash
# Install the .desktop files that grant the dock's processes access to KWin's
# restricted Wayland protocols.
#
# KWin 6.x hides such a protocol from every client whose installed .desktop does
# not declare it via X-KDE-Wayland-Interfaces, matched by the .desktop's Exec=
# canonical path == the client's /proc/PID/exe. Two grants are installed:
#   - surfboard (dock.surfboard.app.desktop, the app ID)
#                           -> org_kde_plasma_window_management (task tracking;
#                               without it the dock sees no windows)
#   - surfboard-thumbnailer -> zkde_screencast_unstable_v1 (live window
#                               thumbnails; without it the hover popup silently
#                               disables itself and the dock runs as before)
# It also installs Dolphin's local-file service menu for pinning .desktop
# launchers through the running dock's control endpoint.
# Re-run after switching between debug/release builds (the paths change).
#
# DEV TOOL ONLY. These entries land in ~/.local/share and SHADOW the packaged
# grants in /usr/share/applications: with the Arch package installed
# (packaging/PKGBUILD), stale dev grants silently break the packaged dock's
# window management. `install-desktop.sh uninstall` removes them.

set -euo pipefail

profile="${1:-debug}"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
service_menus="${XDG_DATA_HOME:-$HOME/.local/share}/kio/servicemenus"

# surfboard.desktop is the host's grant from before the dock.surfboard app ID.
legacy="$apps/surfboard.desktop"

if [[ "$profile" == "uninstall" ]]; then
  rm -fv "$apps/dock.surfboard.app.desktop" "$legacy" \
    "$apps/surfboard-thumbnailer.desktop" "$service_menus/surfboard-add.desktop"
  kbuildsycoca6 >/dev/null 2>&1 || true
  echo "dev grants removed; packaged entries (if installed) now apply"
  exit 0
fi

mkdir -p "$apps"
rm -fv "$legacy"

install_entry() { # name, interfaces, required(0/1)[, desktop file id]
  local name="$1" interfaces="$2" required="$3" id="${4:-$1}"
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
  cat > "$apps/$id.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$name
Exec=$bin
Icon=user-desktop
NoDisplay=true
X-KDE-Wayland-Interfaces=$interfaces
EOF
  echo "installed $apps/$id.desktop -> Exec=$bin"
}

install_entry surfboard org_kde_plasma_window_management 1 dock.surfboard.app
install_entry surfboard-thumbnailer zkde_screencast_unstable_v1 0

# Current KDE service menus live under GenericDataLocation/kio/servicemenus.
# Keep this action top-level and local-file-only: the host deliberately accepts
# desktop launcher and folder paths/file URIs, not arbitrary remote KIO URLs.
# Launchers and folders, alone or together (KIO shows it when every selected
# item matches one of the types); on a folder's empty space it pins that folder.
dock_bin="$(readlink -f "$(dirname "$0")/../target/${profile}/surfboard")"
mkdir -p "$service_menus"
cat > "$service_menus/surfboard-add.desktop" <<EOF
[Desktop Entry]
Type=Service
MimeType=application/x-desktop;inode/directory;
Actions=addToDock;
X-KDE-Priority=TopLevel
X-KDE-Protocols=file

[Desktop Action addToDock]
Name=Add to Dock
Icon=list-add
Exec=$dock_bin --pin %U
EOF
chmod +x "$service_menus/surfboard-add.desktop"
echo "installed $service_menus/surfboard-add.desktop -> Exec=$dock_bin --pin %U"

kbuildsycoca6 >/dev/null 2>&1 || true
echo "refreshed KService cache"
echo "verify: target/${profile}/surfboard --check-wm"
echo "verify thumbnails: copy a uuid from --check-wm, then run:"
echo "  target/${profile}/surfboard-thumbnailer --check-cast <uuid>"
