#!/usr/bin/env bash
# Build Surfboard from this checkout and install it, on any distribution.
#
#   scripts/install.sh                      build, then install under /usr/local
#                                           (asks for sudo for the copy only)
#   scripts/install.sh --prefix ~/.local    install for this user only, no sudo
#   scripts/install.sh --uninstall          remove what an earlier run installed
#                                           (add the same --prefix if you gave one)
#
# Options:
#   --prefix DIR      install under DIR (default /usr/local)
#   --destdir DIR     stage the install under DIR instead (packages): no sudo,
#                     no manifest, no cache refreshes, nothing outside DIR
#   --build-dir DIR   where the build trees go (default build/install)
#   --build-only      build, install nothing
#   --no-build        install what an earlier build left
#   --tests           also build the native module's tests (ctest)
#   --jobs N          parallel build jobs (default: all cores, or
#                     CMAKE_BUILD_PARALLEL_LEVEL for the C++ parts)
#   --skip-checks     skip the dependency checks
#   --uninstall       remove the files listed in the prefix's install manifest
#   -h, --help        this text
#
# Packagers: build with `--build-only`, then install with
# `--no-build --prefix /usr --destdir "$pkgdir"` (packaging/PKGBUILD does).
# The layout below is the only list of installed files: extend it here, and
# every package and source install gets it.
#
# Dependencies, per distribution: docs/install.md.

set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
script="$repo/scripts/install.sh"

prefix=/usr/local
destdir=
build_dir=
mode=all            # all | build | install | uninstall | deploy | remove
tests=OFF
jobs=
checks=1
stage_from=         # internal: --deploy / --remove read their input here

usage() { sed -n '2,/^$/p' "$script" | sed 's/^# \{0,1\}//'; }
say() { printf '%s\n' "$*"; }
step() { printf '\n==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

while (($#)); do
    case "$1" in
        --prefix) prefix=${2:?--prefix needs a directory}; shift 2 ;;
        --prefix=*) prefix=${1#*=}; shift ;;
        --destdir) destdir=${2:?--destdir needs a directory}; shift 2 ;;
        --destdir=*) destdir=${1#*=}; shift ;;
        --build-dir) build_dir=${2:?--build-dir needs a directory}; shift 2 ;;
        --build-dir=*) build_dir=${1#*=}; shift ;;
        --build-only) mode=build; shift ;;
        --no-build) mode=install; shift ;;
        --tests) tests=ON; shift ;;
        --jobs) jobs=${2:?--jobs needs a number}; shift 2 ;;
        --jobs=*) jobs=${1#*=}; shift ;;
        --skip-checks) checks=; shift ;;
        --uninstall) mode=uninstall; shift ;;
        --deploy) mode=deploy; stage_from=${2:?}; shift 2 ;;   # internal (under sudo)
        --remove) mode=remove; stage_from=${2:?}; shift 2 ;;   # internal (under sudo)
        -h|--help) usage; exit 0 ;;
        *) die "unknown option: $1 (see --help)" ;;
    esac
done

# Absolute paths: the prefix is written into the desktop entries and the
# service, and KWin matches them against the running binary's real path.
case "$prefix" in
    /*) ;;
    *) prefix="$PWD/$prefix" ;;
esac
prefix=${prefix%/}
[[ -n "$prefix" ]] || prefix=/
[[ -z "$destdir" || "$destdir" == /* ]] || destdir="$PWD/$destdir"
build_dir=${build_dir:-$repo/build/install}
[[ "$build_dir" == /* ]] || build_dir="$PWD/$build_dir"
if [[ -n "$jobs" ]]; then
    export CARGO_BUILD_JOBS=$jobs CMAKE_BUILD_PARALLEL_LEVEL=$jobs
fi

helpers=(plate tooltip menu thumbnailer klauncher dialog dialog-dim stack-folder)
# Where cargo puts the binaries.
release=${CARGO_TARGET_DIR:-$repo/target}
[[ "$release" == /* ]] || release="$repo/$release"
release="$release/release"
icon_sizes=(512 256 128 64 48 32 16)
manifest_name=install-manifest.txt

# Where systemd's user manager looks for units under this prefix: its search
# path has /usr/lib, /usr/local/lib and ~/.local/share, nothing else.
unit_dir() {
    local home=${HOME:-/nonexistent}
    case "$prefix" in
        /usr | /usr/local) printf '%s\n' "$prefix/lib/systemd/user" ;;
        "$home/.local") printf '%s\n' "${XDG_DATA_HOME:-$home/.local/share}/systemd/user" ;;
        *) printf '%s\n' "$prefix/lib/systemd/user" ;;
    esac
}

# ---------------------------------------------------------------- checks ---

version_at_least() { # have want
    [[ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" == "$2" ]]
}

qt_version() {
    pkg-config --modversion Qt6Core 2>/dev/null && return
    local tool
    for tool in qtpaths6 qtpaths; do
        command -v "$tool" > /dev/null && "$tool" --qt-version 2>/dev/null && return
    done
    command -v qmake6 > /dev/null && qmake6 -query QT_VERSION 2>/dev/null && return
    return 1
}

check_dependencies() {
    step "Checking dependencies"
    local missing=() version

    local command
    for command in cargo cmake pkg-config; do
        command -v "$command" > /dev/null || missing+=("$command (command)")
    done
    # The oldest Rust every dependency accepts (Cargo.lock's rust-version).
    if command -v rustc > /dev/null; then
        version=$(rustc --version | sed -n 's/^rustc \([0-9][0-9.]*\).*/\1/p')
        if [[ -n "$version" ]] && ! version_at_least "$version" 1.88; then
            missing+=("Rust 1.88 or newer (found $version; rustup.rs installs a current one)")
        fi
    fi
    command -v c++ > /dev/null || command -v g++ > /dev/null || command -v clang++ > /dev/null \
        || missing+=("a C++ compiler (g++ or clang++)")
    command -v magick > /dev/null || command -v convert > /dev/null \
        || missing+=("ImageMagick (magick or convert, for the app icon's sizes)")

    # What the Rust binaries link (pkg-config names) and the oldest version
    # known to work, where one is known.
    local module want
    for module in gtk4:4.12 gtk4-layer-shell-0: wayland-client: cairo: dav1d: libturbojpeg:3.0 sqlite3:; do
        want=${module#*:}
        module=${module%%:*}
        if ! version=$(pkg-config --modversion "$module" 2>/dev/null); then
            missing+=("$module (pkg-config module)")
        elif [[ -n "$want" ]] && ! version_at_least "$version" "$want"; then
            missing+=("$module $want or newer (found $version)")
        fi
    done

    # Quickshell runs the dock, Settings and stacks; a build alone (a
    # package's) does not need it.
    local runtime=() other_shell=
    if ! command -v quickshell > /dev/null; then
        runtime+=("quickshell 0.3.0 or newer (command; runs the dock, Settings and stacks)")
    else
        local line
        line=$(quickshell --version 2>/dev/null | head -n1)
        version=$(sed -n 's/^Quickshell \([0-9][0-9.]*\).*/\1/p' <<< "$line")
        if [[ -z "$version" ]]; then
            # A fork under the same command (openSUSE's is noctalia-qs).
            other_shell=$line
        elif ! version_at_least "$version" 0.3.0; then
            runtime+=("quickshell 0.3.0 or newer (found $version)")
        fi
    fi
    if [[ "$mode" == build ]]; then
        ((${#runtime[@]} == 0)) || warn "needed to run, not to build: ${runtime[*]}"
    else
        missing+=(${runtime[@]+"${runtime[@]}"})
    fi

    if ((${#missing[@]})); then
        say "Missing:"
        printf '  - %s\n' "${missing[@]}"
        say "Package names for your distribution: docs/install.md."
        die "install the missing dependencies, then run this again"
    fi

    # Qt, KDE Frameworks, LayerShellQt and Plasma's protocols: CMake finds
    # them, and names what it cannot find. Configure every C++ part now, so a
    # missing one stops the install before the long Rust build.
    local part log
    mkdir -p "$build_dir/check"
    for part in menu thumbnailer klauncher dialog stacks/native; do
        log="$build_dir/check/${part//\//-}.log"
        if ! cmake -S "$repo/$part" -B "$build_dir/check/${part//\//-}" -DCMAKE_BUILD_TYPE=Release \
            -DBUILD_TESTING="$tests" > "$log" 2>&1; then
            say "CMake could not configure $part:"
            # Each CMake error block, up to CMake's next status line.
            awk '/^CMake Error/ { on = 1 } /^(--|Call Stack)/ { on = 0 } on && NF { print "  " $0 }' \
                "$log" | head -n 40
            say "Full log: $log"
            say "Package names for your distribution: docs/install.md."
            die "install the missing dependencies, then run this again"
        fi
    done

    # Older than anything tested: worth trying, worth knowing.
    local tested=() qt
    qt=$(qt_version || true)
    [[ -z "$qt" ]] || version_at_least "$qt" 6.12 || tested+=("Qt $qt (tested: 6.12)")
    version=$(pkg-config --modversion gtk4)
    version_at_least "$version" 4.24 || tested+=("GTK $version (tested: 4.24)")
    if command -v kwin_wayland > /dev/null; then
        version=$(kwin_wayland --version 2>/dev/null | sed -n 's/^kwin[_a-z]* \([0-9][0-9.]*\).*/\1/p' | head -n1)
        [[ -z "$version" ]] || version_at_least "$version" 6.8 || tested+=("KWin $version (tested: 6.8)")
    else
        warn "no kwin_wayland found: Surfboard runs only on KDE Plasma's Wayland session"
    fi
    [[ -z "$other_shell" ]] || tested+=("quickshell is \"${other_shell:-unknown}\", not Quickshell itself (tested: Quickshell 0.3)")
    if ((${#tested[@]})); then
        warn "older than any version Surfboard has been tested with:"
        printf '  - %s\n' "${tested[@]}" >&2
        warn "it may build and run fine; if it doesn't, please open an issue with this output"
    fi
    say "All found."
}

# ----------------------------------------------------------------- build ---

build() {
    if [[ -n "${SUDO_USER:-}" && $EUID -eq 0 ]]; then
        die "run this as your user, not with sudo: it builds as you and asks for sudo only to copy files"
    fi
    [[ -z "$checks" ]] || check_dependencies

    step "Building the dock (cargo)"
    (cd "$repo" && cargo build --release --locked)
    local missing=() name
    for name in surfboard "${helpers[@]/#/surfboard-}"; do
        [[ -x "$release/$name" ]] || missing+=("$name")
    done
    if ((${#missing[@]})); then
        # build.rs only warns when a C++ helper fails (and keeps the
        # compiler's output to itself), so the dock still builds in a dev
        # tree; an install needs every one. Build the missing ones again in
        # view, for the error.
        local part
        for part in $(printf '%s\n' "${missing[@]}" | sed -n 's/^surfboard-\(menu\|thumbnailer\|klauncher\|dialog\).*/\1/p' | sort -u); do
            say "Building $part again, to show why it failed:"
            cmake --build "$build_dir/check/$part" --parallel "${jobs:-${CMAKE_BUILD_PARALLEL_LEVEL:-$(nproc)}}" 2>&1 \
                | grep -E -B2 -A6 "error|Error" | head -n 60 | sed 's/^/  /' || true
        done
        die "not built: ${missing[*]}"
    fi

    step "Building the stacks module (cmake)"
    cmake -S "$repo/stacks/native" -B "$build_dir/stacks-native" \
        -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib \
        -DBUILD_TESTING="$tests"
    cmake --build "$build_dir/stacks-native" --parallel "${jobs:-${CMAKE_BUILD_PARALLEL_LEVEL:-$(nproc)}}"

    # hicolor's index.theme lists sizes up to 512 only; any other size (1024)
    # is invisible to freedesktop icon lookup.
    local size convert=magick
    command -v magick > /dev/null || convert=convert
    mkdir -p "$build_dir/icons"
    for size in "${icon_sizes[@]}"; do
        "$convert" "$repo/assets/app-icon.png" -resize "${size}x${size}" "$build_dir/icons/surfboard-$size.png"
    done
    say "Built."
}

# --------------------------------------------------------------- layout ---

# Copy a packaging file, pointing its executables at this prefix. KWin grants
# a restricted protocol to the entry whose Exec is the client's real path.
install_entry() { # mode source destination
    local into
    into=$(dirname "$3")
    mkdir -p "$into"
    sed -e "s#^\(Exec\|ExecStart\|TryExec\)=/usr/bin/#\1=$prefix/bin/#" \
        -e "s#^\(Exec\|ExecStart\|TryExec\)=/usr/lib/surfboard/#\1=$prefix/lib/surfboard/#" \
        "$2" > "$3"
    chmod "$1" "$3"
}

# Everything Surfboard installs, under $1 (the stage root: a package's
# destdir, or a scratch tree a source install then copies into place).
lay_out() {
    local root=$1 libexec="$1$prefix/lib/surfboard" share="$1$prefix/share" helper size
    [[ -x "$release/surfboard" && -f "$build_dir/stacks-native/qt-versions.json" ]] \
        || die "nothing built in $build_dir yet: run without --no-build first"

    # One public binary; the companions live in lib/surfboard (src/paths.rs
    # looks beside the binary, then in <prefix>/lib/surfboard).
    install -Dm755 "$release/surfboard" "$1$prefix/bin/surfboard"
    for helper in "${helpers[@]}"; do
        install -Dm755 "$release/surfboard-$helper" "$libexec/surfboard-$helper"
    done

    # The stacks runtime (native QML module, UI and the Qt it was built
    # against, qt-versions.json); Quickshell is the system's.
    DESTDIR="$root" cmake --install "$build_dir/stacks-native" --prefix "$prefix" > /dev/null

    local packaging="$repo/packaging"
    install_entry 644 "$packaging/surfboard-stacks.desktop" "$share/applications/surfboard-stacks.desktop"
    install_entry 644 "$packaging/surfboard-settings-surface.desktop" "$share/applications/surfboard-settings-surface.desktop"
    # Surfboard in the app launcher: starts the user service after Quit Dock.
    install_entry 644 "$packaging/dock.surfboard.start.desktop" "$share/applications/dock.surfboard.start.desktop"
    # KWin's restricted-protocol grants (window management, screencast).
    install_entry 644 "$packaging/dock.surfboard.app.desktop" "$share/applications/dock.surfboard.app.desktop"
    install_entry 644 "$packaging/surfboard-thumbnailer.desktop" "$share/applications/surfboard-thumbnailer.desktop"
    # The Trash pin a new install starts with (src/default_pins.rs).
    install_entry 644 "$packaging/dock.surfboard.trash.desktop" "$share/applications/dock.surfboard.trash.desktop"
    # Dolphin's "Add to Dock" service menu (KIO runs only executable ones).
    install_entry 755 "$packaging/surfboard-add.desktop" "$share/kio/servicemenus/surfboard-add.desktop"
    install_entry 644 "$packaging/surfboard.service" "$1$(unit_dir)/surfboard.service"

    install -Dm644 "$repo/LICENSES/ISC.txt" "$share/licenses/surfboard/ISC.txt"
    install -Dm644 "$repo/LICENSES/MIT.txt" "$share/licenses/surfboard/MIT.txt"
    for size in "${icon_sizes[@]}"; do
        install -Dm644 "$build_dir/icons/surfboard-$size.png" \
            "$share/icons/hicolor/${size}x${size}/apps/surfboard.png"
    done
}

# --------------------------------------------------------------- deploy ---

manifest_path() { printf '%s\n' "$prefix/lib/surfboard/$manifest_name"; }

# Run this script again as root when the prefix is not ours to write.
as_owner() { # mode argument
    local probe=$prefix
    while [[ ! -e "$probe" ]]; do probe=$(dirname "$probe"); done
    if [[ -w "$probe" && ( ! -e "$(unit_dir)" || -w "$(unit_dir)" ) ]]; then
        bash "$script" "$1" "$2" --prefix "$prefix"
    else
        say "Copying into $prefix needs root:"
        sudo bash "$script" "$1" "$2" --prefix "$prefix"
    fi
}

# A manifest line is trusted only inside what Surfboard installs.
owned_path() {
    local path=$1
    [[ "$path" == /* && "$path" != *"/../"* && "$path" != *"/./"* ]] || return 1
    case "$path" in
        "$prefix/bin/surfboard" | "$prefix/lib/surfboard/"* | "$prefix/share/applications/"*surfboard* \
            | "$prefix/share/kio/servicemenus/surfboard-add.desktop" | "$prefix/share/licenses/surfboard/"* \
            | "$prefix/share/icons/hicolor/"*/apps/surfboard.png | "$(unit_dir)/surfboard.service")
            return 0 ;;
    esac
    return 1
}

# Copy the staged tree into place (as the prefix's owner). Each file goes in
# by rename, so a running dock keeps the files it has open; files an earlier
# install had and this one does not are removed.
deploy() {
    local stage=$stage_from manifest new_list old_list path
    manifest=$(manifest_path)
    new_list=$(mktemp)
    (cd "$stage" && find . \( -type f -o -type l \) -printf '/%P\n' | sort) > "$new_list"
    printf '%s\n' "$manifest" >> "$new_list"
    while IFS= read -r path; do
        [[ "$path" == "$manifest" ]] && continue
        owned_path "$path" || die "refusing to install outside Surfboard's files: $path"
        mkdir -p "$(dirname "$path")"
        cp -P --preserve=mode "$stage$path" "$path.surfboard-new"
        mv -f "$path.surfboard-new" "$path"
    done < "$new_list"

    if [[ -f "$manifest" ]]; then
        old_list=$(mktemp)
        sort -u "$manifest" > "$old_list"
        while IFS= read -r path; do
            owned_path "$path" && [[ -e "$path" || -L "$path" ]] && rm -f -- "$path"
        done < <(comm -23 "$old_list" <(sort -u "$new_list"))
        rm -f -- "$old_list"
        prune "$prefix/lib/surfboard"
    fi
    mkdir -p "$(dirname "$manifest")"
    sort -u "$new_list" > "$manifest"
    rm -f -- "$new_list"
}

# Remove empty directories under $1 (Surfboard's own tree only).
prune() {
    [[ -d "$1" ]] && find "$1" -depth -type d -empty -delete 2> /dev/null || true
}

# Remove everything the manifest lists (as the prefix's owner).
remove() {
    local manifest=$stage_from path
    while IFS= read -r path; do
        owned_path "$path" || { warn "skipping a path outside Surfboard's files: $path"; continue; }
        [[ -e "$path" || -L "$path" ]] && rm -f -- "$path"
    done < "$manifest"
    rm -f -- "$manifest"
    prune "$prefix/lib/surfboard"
    rmdir "$prefix/share/licenses/surfboard" 2> /dev/null || true
}

# Caches and the user's service manager: as the user, after the copy.
refresh_session() {
    if command -v systemctl > /dev/null && systemctl --user show-environment > /dev/null 2>&1; then
        systemctl --user daemon-reload || true
    fi
    # KDE's service cache misses entries replaced in place; KWin reads the
    # protocol grants through it.
    command -v kbuildsycoca6 > /dev/null && kbuildsycoca6 > /dev/null 2>&1 || true
}

warn_about_shadows() {
    local data_home=${XDG_DATA_HOME:-$HOME/.local/share} dirs=${XDG_DATA_DIRS:-/usr/local/share:/usr/share}
    # scripts/install-desktop.sh's development grants come first in KWin's
    # lookup and point at a checkout's target/.
    if [[ "$prefix" != "$HOME/.local" && -f "$data_home/applications/dock.surfboard.app.desktop" ]]; then
        warn "$data_home/applications/dock.surfboard.app.desktop (development grants from scripts/install-desktop.sh) overrides this install's; remove it with: scripts/install-desktop.sh uninstall"
    fi
    if [[ "$prefix" != /usr && -x /usr/bin/surfboard ]]; then
        warn "a packaged Surfboard is installed in /usr too: their services and desktop entries share names, so keep only one"
    fi
    if [[ "$prefix" != "$HOME/.local" && ":$dirs:" != *":$prefix/share:"* && ":$dirs:" != *":$prefix/share/:"* ]]; then
        warn "$prefix/share is not in XDG_DATA_DIRS: KWin will not find Surfboard's desktop entries (and the dock sees no windows)"
    fi
    case "$prefix" in
        /usr | /usr/local | "$HOME/.local") ;;
        *) warn "systemd does not look for user services under $prefix: link $(unit_dir)/surfboard.service into ~/.config/systemd/user" ;;
    esac
}

install_files() {
    if [[ -n "$destdir" ]]; then
        step "Staging into $destdir$prefix"
        lay_out "$destdir"
        say "Staged."
        return
    fi
    step "Installing into $prefix"
    local stage="$build_dir/stage"
    rm -rf -- "$stage"
    mkdir -p "$stage"
    lay_out "$stage"
    as_owner --deploy "$stage"
    rm -rf -- "$stage"
    refresh_session
    warn_about_shadows

    say "Installed Surfboard under $prefix."
    local unit fragment
    unit="$(unit_dir)/surfboard.service"
    fragment=$(systemctl --user show -P FragmentPath surfboard.service 2> /dev/null || true)
    if [[ -n "$fragment" && "$fragment" != "$unit" ]]; then
        warn "systemd runs surfboard.service from $fragment, not this install's $unit"
    elif systemctl --user is-active --quiet surfboard.service 2> /dev/null; then
        say "Restart the running dock to use it:  systemctl --user restart surfboard.service"
    else
        say "Start it, and at every login from now on:  systemctl --user enable --now surfboard.service"
    fi
}

uninstall() {
    local manifest
    manifest=$(manifest_path)
    [[ -f "$manifest" ]] || die "no Surfboard install under $prefix ($manifest is missing); give the --prefix you installed with"
    step "Uninstalling from $prefix"
    # Stop and disable the service only when it is this install's unit (a
    # packaged Surfboard in /usr may be the one running).
    if [[ "$(systemctl --user show -P FragmentPath surfboard.service 2> /dev/null)" == "$(unit_dir)/surfboard.service" ]]; then
        systemctl --user disable --now surfboard.service 2> /dev/null || true
    fi
    as_owner --remove "$manifest"
    refresh_session
    say "Removed. Your settings and pins stay in ~/.config/surfboard, ~/.local/state/surfboard and ~/.cache/surfboard."
}

case "$mode" in
    all) build; install_files ;;
    build) build ;;
    install) install_files ;;
    uninstall) uninstall ;;
    deploy) deploy ;;
    remove) remove ;;
esac
