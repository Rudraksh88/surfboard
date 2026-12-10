#!/usr/bin/env bash
# Install what scripts/install.sh needs to build Surfboard, from the
# distribution's own packages, in a fresh container (.github/workflows/
# distributions.yml). Every list below names what a user of that distribution
# installs (docs/install.md). A name that does not exist is reported, with all
# the others, rather than stopping at the first. Debian's and Ubuntu's list
# also names kio6, KIO's workers (file: and the rest): a desktop has them, a
# container installed without recommends does not.
#
#   .github/ci/install-deps.sh arch|fedora|tumbleweed|debian|ubuntu

set -euo pipefail

distro=${1:?which distribution}
out=${GITHUB_WORKSPACE:-$PWD}/report-packages.txt
: > "$out"
failed=()

# Install a list; when the whole list fails, try each name alone to name the
# ones that do not exist.
install_list() { # installer... -- names...
    local installer=() name
    while [[ "$1" != -- ]]; do installer+=("$1"); shift; done
    shift
    if "${installer[@]}" "$@"; then
        printf '%s\n' "$@" >> "$out"
        return
    fi
    for name in "$@"; do
        if "${installer[@]}" "$name" > /dev/null 2>&1; then
            printf '%s\n' "$name" >> "$out"
        else
            failed+=("$name")
            printf '::error::%s: no package %s\n' "$distro" "$name"
        fi
    done
}

case "$distro" in
arch)
    pacman -Syu --noconfirm --needed base-devel > /dev/null
    install_list pacman -S --noconfirm --needed -- \
        rust cmake imagemagick pkgconf qt6-base qt6-declarative qt6-wayland qt6-svg qt6-shadertools \
        kio kservice kiconthemes karchive kwindowsystem layer-shell-qt plasma-wayland-protocols \
        wayland-protocols gtk4 gtk4-layer-shell cairo wayland dav1d libjpeg-turbo sqlite fontconfig \
        quickshell
    ;;
fedora)
    # Fedora's packages provide their CMake and pkg-config names; the report
    # turns them into package names.
    install_list dnf -y install -- \
        gcc-c++ cmake pkgconf-pkg-config ImageMagick rust cargo qt6-qtbase-private-devel \
        'cmake(Qt6Core)' 'cmake(Qt6Gui)' 'cmake(Qt6Widgets)' 'cmake(Qt6DBus)' 'cmake(Qt6Concurrent)' \
        'cmake(Qt6Qml)' 'cmake(Qt6Quick)' 'cmake(Qt6QuickTest)' 'cmake(Qt6Test)' 'cmake(Qt6Svg)' \
        'cmake(Qt6WaylandClient)' 'cmake(Qt6ShaderTools)' \
        'cmake(KF6KIO)' 'cmake(KF6Config)' 'cmake(KF6IconThemes)' 'cmake(KF6Archive)' \
        'cmake(KF6Service)' 'cmake(KF6WindowSystem)' 'cmake(LayerShellQt)' 'cmake(PlasmaWaylandProtocols)' \
        'pkgconfig(gtk4)' 'pkgconfig(gtk4-layer-shell-0)' 'pkgconfig(wayland-client)' \
        'pkgconfig(wayland-protocols)' 'pkgconfig(cairo)' 'pkgconfig(dav1d)' 'pkgconfig(libturbojpeg)' \
        'pkgconfig(sqlite3)' 'pkgconfig(fontconfig)'
    # Fedora's own quickshell is older than 0.3.0; the COPR has a current one.
    if { dnf -y install dnf5-plugins || dnf -y install dnf-plugins-core; } > /dev/null 2>&1 \
        && dnf -y copr enable errornointernet/quickshell > /dev/null; then
        install_list dnf -y install -- quickshell
    else
        failed+=("quickshell (COPR errornointernet/quickshell)")
    fi
    ;;
tumbleweed)
    zypper --non-interactive refresh > /dev/null
    install_list zypper --non-interactive install --no-recommends -- \
        gcc-c++ cmake pkgconf ImageMagick rust cargo qt6-gui-private-devel \
        'cmake(Qt6Core)' 'cmake(Qt6Gui)' 'cmake(Qt6Widgets)' 'cmake(Qt6DBus)' 'cmake(Qt6Concurrent)' \
        'cmake(Qt6Qml)' 'cmake(Qt6Quick)' 'cmake(Qt6QuickTest)' 'cmake(Qt6Test)' 'cmake(Qt6Svg)' \
        'cmake(Qt6WaylandClient)' 'cmake(Qt6ShaderTools)' \
        'cmake(KF6KIO)' 'cmake(KF6Config)' 'cmake(KF6IconThemes)' 'cmake(KF6Archive)' \
        'cmake(KF6Service)' 'cmake(KF6WindowSystem)' 'cmake(LayerShellQt)' 'cmake(PlasmaWaylandProtocols)' \
        'pkgconfig(gtk4)' 'pkgconfig(gtk4-layer-shell-0)' 'pkgconfig(wayland-client)' \
        'pkgconfig(wayland-protocols)' 'pkgconfig(cairo)' 'pkgconfig(dav1d)' 'pkgconfig(libturbojpeg)' \
        'pkgconfig(sqlite3)' 'pkgconfig(fontconfig)' \
        quickshell
    ;;
debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update > /dev/null
    install_list apt-get install -y --no-install-recommends -- \
        ca-certificates curl build-essential cmake pkgconf imagemagick cargo rustc \
        qt6-base-dev qt6-base-private-dev qt6-declarative-dev qt6-wayland-dev qt6-wayland-dev-tools \
        qt6-shadertools-dev qt6-shader-baker qt6-svg-dev \
        libkf6kio-dev libkf6config-dev libkf6iconthemes-dev libkf6archive-dev libkf6service-dev \
        libkf6windowsystem-dev extra-cmake-modules liblayershellqtinterface-dev plasma-wayland-protocols \
        libgtk-4-dev libgtk4-layer-shell-dev libwayland-dev wayland-protocols libcairo2-dev libdav1d-dev \
        libturbojpeg0-dev libsqlite3-dev libfontconfig-dev \
        kio6 quickshell
    ;;
*)
    printf 'unknown distribution: %s\n' "$distro" >&2
    exit 2
    ;;
esac

# Surfboard's dependencies need Rust 1.88; an older one is reported, and the
# build uses a current one from rustup.
rust=$(rustc --version 2> /dev/null | sed -n 's/^rustc \([0-9][0-9.]*\).*/\1/p' || true)
if [[ -z "$rust" || "$(printf '%s\n%s\n' 1.88 "$rust" | sort -V | head -n1)" != 1.88 ]]; then
    printf '%s\n' "rustc ${rust:-missing}: older than 1.88, so the build uses rustup's" > "${GITHUB_WORKSPACE:-$PWD}/report-rust.txt"
    printf '::warning::%s: the distribution'"'"'s Rust (%s) is older than 1.88; building with rustup'"'"'s\n' "$distro" "${rust:-missing}"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal > /dev/null
    [[ -z "${GITHUB_PATH:-}" ]] || printf '%s\n' "$HOME/.cargo/bin" >> "$GITHUB_PATH"
else
    printf '%s\n' "rustc $rust (the distribution's)" > "${GITHUB_WORKSPACE:-$PWD}/report-rust.txt"
fi

if ((${#failed[@]})); then
    printf 'Not installed: %s\n' "${failed[*]}"
fi
# Missing packages warn; the build says whether they mattered.
: > "${GITHUB_WORKSPACE:-$PWD}/report-missing.txt"
((${#failed[@]} == 0)) || printf '%s\n' "${failed[@]}" > "${GITHUB_WORKSPACE:-$PWD}/report-missing.txt"
