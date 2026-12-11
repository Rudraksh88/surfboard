# Stacks packaging

The local-tree Arch package installs the stacks runtime alongside the dock and
depends on the distribution's `quickshell` package. No checkout, compiler or
build on first opening is needed after installation. Build from `packaging/`
with `makepkg -sf`; install the resulting `surfboard-*.pkg.tar.zst` with pacman
when ready to switch builds. This is a local-tree package; the AUR ones, which
fetch their source, are in [packaging/aur](../packaging/aur/README.md).
The package builds and lays out its files with `scripts/install.sh`, as a
source install on any distribution does ([install.md](install.md)); the paths
below are the package's prefix, `/usr`, and a source install's are the same
under `/usr/local` (or the prefix it was given).

## Installed layout

`/usr/lib/surfboard/stacks/` contains:

- production `ui/` QML/JavaScript and its singleton `qmldir`;
- `qml/Surfboard/Stacks/Native/`: module metadata, native library and plugin;
- `qt-versions.json`, the Qt versions the native module was compiled against
  (the oldest it runs on).

The folder adapter, `surfboard-stack-folder` (Rust, `stacks/folder/`), sits
with the other helpers in `/usr/lib/surfboard/`. There is no Python in the
runtime: the dock resolves and starts the stacks runtime itself
(`src/stack_runtime.rs`) since 2026-09-29.

Quickshell is `/usr/bin/quickshell` from pacman, found on `PATH`. The thumbnail
shader is embedded in the native library's Qt resources. Tests, source shaders,
headers, development probes and build trees are not installed. The native
libraries use `$ORIGIN` RPATH to find each other in their installed directory.

The dock resolves the stacks files relative to its own executable's
installation prefix, not the checkout used to compile it. A binary under a
checkout's `target/` uses that checkout's stacks files and its sibling adapter.
It selects one complete set, the installed files or the checkout's, and runs
them with the system Quickshell. Missing files or a missing Quickshell produce
an actionable startup failure; they never silently select a different
installed runtime.

`surfboard --stacks --check` validates required files and prints their paths
without opening a window. It does not prove Qt ABI compatibility or native
interaction behavior. `surfboard --stacks` takes the options the old
`launch.py` did (`--folder`, `--view`, `--limit`, `--pin-x`, `--bottom`,
`--cache`, `--capture`, `--timeout`, `--host`) and opens a standalone stack, or
with `--host` runs the resident helper protocol on stdin and stdout, as the
dock does. The hidden `surfboard-stacks.desktop` registers the app ID passed to
Quickshell (`QS_APP_ID`); it does not grant restricted protocols, and its `Exec`
is `true`. KWin takes `X-KDE-Wayland-Interfaces` from the first application
entry whose `Exec` resolves to a client's executable
(`fetchProcessServiceField`, KWin 6.7), so a second entry on `/usr/bin/surfboard`
shadows `dock.surfboard.app.desktop` (then `surfboard.desktop`): package
release 41 pointed this entry at `/usr/bin/surfboard --stacks` and the dock
lost window management (`surfboard --check-wm`: "the requested global was not
found in the registry"). A test (`paths::tests`) keeps packaged application entries on
distinct executables.

## Dependencies and rebuilds

`quickshell>=0.3.0` is a hard dependency, and the adapter links the system
`dav1d` (AVIF) and `libjpeg-turbo`. Python and Pillow are no longer needed.
FFmpeg (including ffprobe) stays optional: uncached videos retain their MIME
icons when it is absent. Existing video size, work-budget, signature and cache bounds remain
unchanged.

Quickshell uses private Qt APIs, and Arch rebuilds it whenever Qt changes. That
only holds on a fully upgraded system: after a partial upgrade (a newer
`quickshell` over an older Qt) it fails to load with an undefined Qt symbol.
Keep the system current with `pacman -Syu`. A system held back on an older Qt
can install the archived Arch build made for that Qt instead. For Qt 6.11.1
that is 0.3.0-2, which passes the stacks checks:

```sh
sudo pacman -U --asdeps https://archive.archlinux.org/packages/q/quickshell/quickshell-0.3.0-2-x86_64.pkg.tar.zst
```

The next full `pacman -Syu` then upgrades Qt and Quickshell together.

The Surfboard native module imports no private Qt symbols, so it keeps
working on every Qt newer than the one it was built with; a Qt update needs no
rebuild. Its QML files are not compiled ahead of time (`NO_CACHEGEN` in
`stacks/native/CMakeLists.txt`): qmlcachegen's output imports private
`QQmlPrivate` symbols (`AOTCompiledContext::mark`,
`AOTLookupValidation::validateLookupSignature`), which hold only for the Qt it
was built with. Qt compiles the files on first load and caches them on disk; on
2026-11-16 loading the module took the same time either way (about 51 ms for a
whole `qml` process, median of 25). The `private-qt-symbols` test
(`stacks/native/check_private_qt.sh`) fails the build if any private Qt symbol
comes back. Through package release 138 the module imported those symbols, and
the dock refused any Qt other than the build's: every Qt update stopped the dock
surface, Settings and stacks until the package was rebuilt.

The Qt dependencies stay unversioned, so a Qt update never blocks
`pacman -Syu`. The package still records the upstream versions of Qt6Core,
Qt6Quick and Qt6WaylandClient in `qt-versions.json`, because the module's Qt
symbols are versioned per minor release and need at least the build's Qt.
Before starting Quickshell (for the dock surface, Settings and stacks), the dock
compares them, as numbers, with the installed libraries (the version suffix of
each `lib<name>.so.6` under `LD_LIBRARY_PATH`, then `/usr/lib`, `/usr/lib64`
and `/usr/lib/<arch>-linux-gnu`, as Arch, Fedora/openSUSE and Debian/Ubuntu
keep them). Only an older
installed Qt, after a partial upgrade or a downgrade, stops it: "Surfboard was
built with Qt X, and the installed Qt Y is older: update Qt or rebuild
surfboard." When that stops the dock surface, the dock posts it once as a
notification ("The dock couldn't start") and keeps trying, so it comes back by
itself once Qt is updated. Settings reports it as "Couldn't open Settings" and
a stack as "Folder stack failed", each on the click that fails. A library it
cannot find or read a version from is not reported.

## Development

Install `quickshell` from pacman; the checkout uses it too. From the checkout root:

```sh
scripts/stacks-run.sh --check
scripts/stacks-run.sh --folder ~/Downloads --view fan
```

`stacks-run.sh` builds the native module when needed, then the dock and the
adapter (`cargo build`), and runs `target/debug/surfboard --stacks` with its
arguments. `SURFBOARD_QUICKSHELL` overrides the Quickshell command or path; its
Qt compatibility is the caller's responsibility. `SURFBOARD_STACK_BACKEND`
names another folder adapter.

To build without pacman resolving dependencies, use `--nodeps`, which skips
installing the depends, makedepends and checkdepends: install new ones,
including `quickshell`, by hand. From `packaging/`:

```sh
makepkg -f -c --nodeps &&
  sudo pacman -U --noconfirm --overwrite='*' surfboard-0.1.0-19-x86_64.pkg.tar.zst &&
  systemctl --user restart surfboard.service
```

Update the file name when `pkgver` or `pkgrel` changes.

## Validation

`makepkg` runs the Rust (dock and adapter), Node (dock, Settings and Fan
logic) and native CTest suites. `scripts/release-check.sh` also checks the
development runtime.
The opt-in hosted Wayland tests (`stacks/test_hosted.py`, Python as a dev tool
only) start the helper through `surfboard --stacks --host`;
`STACKS_TEST_SURFBOARD` selects an installed or staged binary:

```sh
STACKS_TEST_OUTPUT=eDP-1 STACKS_TEST_SURFBOARD=/usr/bin/surfboard \
  PYTHONPATH=stacks python3 -m unittest \
  test_hosted.HostedTests.test_reuse_reversal_transfer_cancellation_and_host_exit
```

Two ignored harnesses repeat the staged checks after a package build:
`build/stacks-package-review/check.py` (package in a bwrap namespace with the
checkout hidden: `--check`, hosted lifecycle, Fan/Grid captures with previews,
staged dock opening and closing) and `qt-guard.py` (rebuild notice for a
mismatched Qt record, then recovery). Results are recorded in the
[stacks plan](stacks-plan.md#packaging-the-stacks-runtime--2026-09-25).

Release acceptance must run with the checkout inaccessible, development runtime
overrides unset, and package files providing every runtime asset. Check actual
Wayland Fan/Grid openings, image/video previews, native actions and drag, focus
loss/Escape/close tile, resident reopening and host exit. Build success alone
does not establish that acceptance. Existing Better Blur DX configuration is a
session prerequisite; packaging does not change effects or KWin settings.

User-local desktop grants installed by `scripts/install-desktop.sh` shadow
packaged grants. When switching to the installed dock, remove or update those
development grants as described by `scripts/release-check.sh`, then refresh the
desktop database. Multi-output/hot-unplug validation still requires that hardware.
