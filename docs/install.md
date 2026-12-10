# Installing Surfboard

Surfboard is a dock for KDE Plasma's Wayland session. On Arch Linux, build its
package (below). On any other distribution, `scripts/install.sh` builds the
checkout and installs it under `/usr/local`; packages for other distributions
are welcome as contributions, and the same script is meant to do their work
(see "For packagers").

## Requirements

- **KDE Plasma 6 on Wayland** (KWin). Tested with KWin 6.8.
- **Quickshell 0.3.0 or newer**: it runs the dock, Settings and folder stacks.
- To build:
  - Rust 1.88 or newer (cargo; [rustup](https://rustup.rs) when the
    distribution's is older), CMake 3.21 or newer, a C++ compiler,
    pkg-config, ImageMagick.
  - Qt 6: Core, Gui, Widgets, Qml, Quick, WaylandClient, ShaderTools, DBus,
    Concurrent and the private GUI headers. Tested with Qt 6.12.
  - KDE Frameworks 6: KIO, KConfig, KIconThemes, KArchive, KService,
    KWindowSystem.
  - LayerShellQt and Plasma's Wayland protocols (plasma-wayland-protocols).
  - GTK 4.12 or newer (tested with 4.24) and gtk4-layer-shell.
  - wayland-client, cairo, dav1d, libjpeg-turbo (TurboJPEG), SQLite 3,
    fontconfig.
- At run time also KPipeWire, for live window previews.
- Optional: ffmpeg, for video thumbnails in folder stacks; and the
  [Better Blur RX](https://github.com/Rudraksh88/better-blur-rx) KWin effect,
  for the blur behind the dock's glass.

Surfboard has been run on Arch Linux only so far. The Distributions workflow
(`.github/workflows/distributions.yml`) builds it and runs its native tests on
Arch, Fedora, openSUSE Tumbleweed, Debian and Ubuntu from their own packages;
each job's summary lists the versions it built against and the packages it
installed. Older versions than the tested ones may well work;
`scripts/install.sh` says when it finds one, and an issue with its output
helps the next person.

### Package names

Arch Linux:

    sudo pacman -S --needed rust cmake imagemagick pkgconf qt6-base qt6-declarative \
        qt6-wayland qt6-svg qt6-shadertools kio kservice kiconthemes karchive \
        kwindowsystem layer-shell-qt kpipewire wayland-protocols gtk4 gtk4-layer-shell \
        cairo wayland dav1d libjpeg-turbo fontconfig quickshell

Other distributions: the names differ; `scripts/install.sh` lists what it
cannot find, by pkg-config module or CMake package. Corrections and lists for
your distribution are welcome.

## Arch Linux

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
