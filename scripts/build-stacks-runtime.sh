#!/usr/bin/env bash
# Build the private Quickshell runtime from the pinned source used by PKGBUILD.
# Also usable for development: source-dir build/quickshell-local.
set -euo pipefail
if (( $# != 2 )); then
    echo "Usage: $0 <quickshell-0.3.1-source-dir> <build-dir>" >&2
    exit 2
fi
cmake -S "$1" -B "$2" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX=/usr -DDISTRIBUTOR=Surfboard -DGIT_REVISION=v0.3.1 \
    -DBUILD_TESTING=OFF -DCRASH_HANDLER=OFF -DUSE_JEMALLOC=ON -DSOCKETS=ON \
    -DWAYLAND=ON -DWAYLAND_WLR_LAYERSHELL=ON \
    -DWAYLAND_SESSION_LOCK=OFF -DWAYLAND_TOPLEVEL_MANAGEMENT=OFF \
    -DHYPRLAND=OFF -DSCREENCOPY=OFF -DX11=OFF -DI3=OFF \
    -DSERVICE_STATUS_NOTIFIER=OFF -DSERVICE_PIPEWIRE=OFF -DSERVICE_MPRIS=OFF \
    -DSERVICE_PAM=OFF -DSERVICE_POLKIT=OFF -DSERVICE_GREETD=OFF \
    -DSERVICE_UPOWER=OFF -DSERVICE_NOTIFICATIONS=OFF -DBLUETOOTH=OFF -DNETWORK=OFF
cmake --build "$2" --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-2}"
