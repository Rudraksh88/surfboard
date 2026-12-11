# Installing Surfboard

Surfboard is a dock for KDE Plasma's Wayland session. On Arch Linux, build its
package (below). On any other distribution, `scripts/install.sh` builds the
checkout and installs it under `/usr/local`; packages for other distributions
are welcome as contributions, and the same script is meant to do their work
(see "For packagers").

## Requirements

- **KDE Plasma 6 on Wayland** (KWin). Run day to day on KWin 6.8.
- **Quickshell 0.3.0 or newer**: it runs the dock, Settings and folder stacks.
- To build:
  - Rust 1.88 or newer (cargo; [rustup](https://rustup.rs) when the
    distribution's is older), CMake 3.21 or newer, a C++ compiler,
    pkg-config, ImageMagick.
  - Qt 6: Core, Gui, Widgets, Qml, Quick, WaylandClient, ShaderTools, DBus,
    Concurrent, Svg and the private GUI headers.
  - KDE Frameworks 6: KIO, KConfig, KIconThemes, KArchive, KService,
    KWindowSystem.
  - LayerShellQt, and Plasma's Wayland protocols with version 6 of the
    screencast protocol (plasma-wayland-protocols 1.23 has it, 1.20 does not).
  - GTK 4.12 or newer and gtk4-layer-shell.
  - wayland-client, cairo, dav1d, libjpeg-turbo's TurboJPEG 3.0 or newer,
    SQLite 3, fontconfig.
- At run time also KPipeWire (live window previews) and KIO's workers, which
  a Plasma desktop has.
- Optional: ffmpeg, for video thumbnails in folder stacks.
- A must for the glass to look right: the
  [Better Blur RX](https://github.com/Rudraksh88/better-blur-rx) KWin effect.
  Surfboard runs on KWin's own blur, but that gives the glass hard, staircased
  corners instead of smooth squircles, and the Fan stack's labels hard,
  blocky patches of blur.

### Where it builds

The Distributions workflow (`.github/workflows/distributions.yml`) builds
Surfboard from each distribution's own packages, stages an install and runs
its native tests; each job's summary lists the versions it built against and
the packages it installed. Surfboard itself has run on Arch only so far.

| Distribution | Builds and passes | Versions (Qt, KDE Frameworks, KWin) |
| --- | --- | --- |
| Arch Linux | yes | 6.12, 6.32, 6.8 |
| Fedora 44 | yes (Quickshell from a COPR, below) | 6.11, 6.32, 6.8 |
| openSUSE Tumbleweed | yes (its `quickshell` is the noctalia-qs fork) | 6.12, 6.32, 6.8 |
| Debian testing | yes | 6.11, 6.32, 6.7 |
| Ubuntu 26.04 | no, planned ([ROADMAP](../ROADMAP.md)): TurboJPEG 2.1, Plasma's protocols 1.20, no Quickshell | 6.10, 6.24, 6.6 |
| Debian 13 | no: Plasma 6.3 (LayerShellQt, protocols), TurboJPEG 2.1, no Quickshell | 6.8, 6.13, 6.3 |

Older versions than these may well work; `scripts/install.sh` says when it
finds one, and an issue with its output helps the next person.

### Packages to install

Each list is the one the workflow installs (the ones it needs only for the
tests left out).

Arch Linux (or use the package, below):

    sudo pacman -S --needed base-devel rust cmake imagemagick pkgconf qt6-base \
        qt6-declarative qt6-wayland qt6-svg qt6-shadertools kio kservice kiconthemes \
        karchive kwindowsystem layer-shell-qt plasma-wayland-protocols wayland-protocols \
        gtk4 gtk4-layer-shell cairo wayland dav1d libjpeg-turbo sqlite fontconfig quickshell

Fedora 44 (Fedora's own `quickshell` is older than 0.3.0):

    sudo dnf copr enable errornointernet/quickshell
    sudo dnf install gcc-c++ cmake pkgconf-pkg-config ImageMagick rust cargo \
        qt6-qtbase-devel qt6-qtbase-private-devel qt6-qtdeclarative-devel \
        qt6-qtshadertools-devel qt6-qtsvg-devel kf6-kio-devel kf6-kconfig-devel \
        kf6-kiconthemes-devel kf6-karchive-devel kf6-kservice-devel kf6-kwindowsystem-devel \
        layer-shell-qt-devel plasma-wayland-protocols-devel gtk4-devel gtk4-layer-shell-devel \
        wayland-devel wayland-protocols-devel cairo-devel libdav1d-devel turbojpeg-devel \
        sqlite-devel fontconfig-devel quickshell

openSUSE Tumbleweed:

    sudo zypper install gcc-c++ cmake pkgconf ImageMagick rust cargo qt6-core-devel \
        qt6-gui-devel qt6-gui-private-devel qt6-widgets-devel qt6-dbus-devel \
        qt6-concurrent-devel qt6-qml-devel qt6-quick-devel qt6-waylandclient-devel \
        qt6-shadertools-devel qt6-svg-devel kf6-kio-devel kf6-kconfig-devel \
        kf6-kiconthemes-devel kf6-karchive-devel kf6-kservice-devel kf6-kwindowsystem-devel \
        layer-shell-qt6-devel plasma-wayland-protocols gtk4-devel gtk4-layer-shell-devel \
        wayland-devel wayland-protocols-devel cairo-devel dav1d-devel libjpeg8-devel \
        sqlite3-devel fontconfig-devel quickshell

Debian testing:

    sudo apt install build-essential cmake pkgconf imagemagick cargo rustc qt6-base-dev \
        qt6-base-private-dev qt6-declarative-dev qt6-wayland-dev qt6-wayland-dev-tools \
        qt6-shadertools-dev qt6-shader-baker qt6-svg-dev libkf6kio-dev libkf6config-dev \
        libkf6iconthemes-dev libkf6archive-dev libkf6service-dev libkf6windowsystem-dev \
        extra-cmake-modules liblayershellqtinterface-dev plasma-wayland-protocols \
        libgtk-4-dev libgtk4-layer-shell-dev libwayland-dev wayland-protocols libcairo2-dev \
        libdav1d-dev libturbojpeg0-dev libsqlite3-dev libfontconfig-dev kio6 quickshell

Elsewhere, `scripts/install.sh` lists what it cannot find, by pkg-config
module or CMake package. Lists for other distributions are welcome.

## Arch Linux

The AUR packages, `surfboard` (the latest release) and `surfboard-git` (the
latest commit), go up once the AUR takes new accounts again; their PKGBUILDs
are in [packaging/aur](../packaging/aur/README.md). Until then, from a clone,
with the local-tree package:

    git clone https://github.com/Rudraksh88/surfboard
    cd surfboard/packaging
    makepkg -si
    systemctl --user enable --now surfboard.service

To update: `git pull && cd packaging && makepkg -fi`, then
`systemctl --user restart surfboard.service`.

## Any distribution: from source

    git clone https://github.com/Rudraksh88/surfboard
    cd surfboard
    scripts/install.sh
    systemctl --user enable --now surfboard.service

The script checks the dependencies, builds as you (cargo, then CMake), and
asks for `sudo` only to copy the files into `/usr/local`. Run it as yourself,
not with `sudo`. `scripts/install.sh --prefix ~/.local` installs for your user
only, with no `sudo`.

To update: `git pull && scripts/install.sh`, then
`systemctl --user restart surfboard.service`. Files an update no longer
installs are removed; a running dock keeps working until the restart.

To uninstall: `scripts/install.sh --uninstall` (with the same `--prefix` if
you gave one). It stops and disables the service and removes every file it
installed (listed in `<prefix>/lib/surfboard/install-manifest.txt`). Your
settings and pins stay in `~/.config/surfboard`, `~/.local/state/surfboard` and
`~/.cache/surfboard`.

Install only one Surfboard: a package in `/usr` and a source install share the
service and the desktop entries' names. And `scripts/install-desktop.sh`
(development only) puts grants in `~/.local/share/applications` that override
an installed dock's; `scripts/install-desktop.sh uninstall` removes them.

### What goes where

Under the prefix (`/usr/local`, or `/usr` for the Arch package):

- `bin/surfboard`, the dock;
- `lib/surfboard/`: its helpers (`surfboard-plate`, `-tooltip`, `-menu`,
  `-thumbnailer`, `-klauncher`, `-dialog`, `-dialog-dim`, `-stack-folder`) and
  `stacks/`, the QML runtime and native module ([stacks-packaging.md](stacks-packaging.md));
- `share/applications/`: the desktop entries, two of them KWin's grants of
  window management (`dock.surfboard.app.desktop`) and screencasting
  (`surfboard-thumbnailer.desktop`), whose `Exec` is the installed path;
- `share/kio/servicemenus/surfboard-add.desktop`, Dolphin's Add to Dock;
- `share/icons/hicolor/*/apps/surfboard.png` and `share/licenses/surfboard/`;
- `lib/systemd/user/surfboard.service` (under `~/.local` the user unit goes in
  `~/.local/share/systemd/user`, where systemd looks).

The prefix must be one KWin and systemd search: `/usr/local` and `~/.local`
are, by default; the script warns about any other.

## For packagers

`scripts/install.sh` is the only list of installed files. Build with
`--build-only`, then stage with `--no-build --prefix /usr --destdir "$pkgdir"`:

    scripts/install.sh --build-only --tests --prefix /usr --build-dir "$srcdir/build"
    scripts/install.sh --no-build --prefix /usr --destdir "$pkgdir" --build-dir "$srcdir/build"

`--tests` also builds the native module's tests, run with
`ctest --test-dir <build-dir>/stacks-native`; the other checks are
`cargo test --release` and `node --test stacks/*.test.cjs stacks/*.test.mjs`.
`--jobs N` (or `CMAKE_BUILD_PARALLEL_LEVEL`) limits the build's parallelism.
`packaging/PKGBUILD` is the worked example. The package's Qt dependency should
stay unversioned: the dock compares the installed Qt with the one it was built
with and refuses only an older one ([stacks-packaging.md](stacks-packaging.md)).
