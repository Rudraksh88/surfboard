# Stacks packaging

The local-tree Arch package installs the stacks runtime alongside the dock and
depends on the distribution's `quickshell` package. No checkout, compiler or
build on first opening is needed after installation. Build from `packaging/`
with `makepkg -sf`; install the resulting `surfboard-*.pkg.tar.zst` with pacman
when ready to switch builds. This remains a local-tree package, not an AUR release.

## Installed layout

`/usr/lib/surfboard/stacks/` contains:

- `launch.py`, `runtime.py`, the bounded folder adapter and preview modules;
- production `ui/` QML/JavaScript and its singleton `qmldir`;
- `qml/Surfboard/Stacks/Native/`: module metadata, native library and plugin;
- `qt-versions.json`, the Qt versions the native module was compiled against.

Quickshell is `/usr/bin/quickshell` from pacman, found on `PATH`. The thumbnail
shader is embedded in the native library's Qt resources. Tests, source shaders,
headers, development probes and build trees are not installed. The native
libraries use `$ORIGIN` RPATH to find each other in their installed directory.

Rust resolves `stacks/launch.py` relative to the executable's installation prefix,
not the checkout used to compile it. A binary under a checkout's `target/` uses
that checkout's stacks files. The launcher then selects one complete set of
stacks files, the installed siblings or the checkout's, and runs them with the
system Quickshell. Missing files or a missing Quickshell produce an actionable
startup failure; they never silently select a different installed runtime.

`/usr/lib/surfboard/stacks/launch.py --check` validates required files and prints
their paths without opening a window. It does not prove Qt ABI compatibility or
native interaction behavior. The hidden `surfboard-stacks.desktop` registers the
app ID the launcher passes to Quickshell (`QS_APP_ID`); it does not grant
restricted protocols.

## Dependencies and rebuilds

`quickshell>=0.3.0`, Python and Pillow are hard dependencies. FFmpeg (including
ffprobe) stays optional: uncached videos retain their MIME icons when it is
absent. Existing video size, work-budget, signature and cache bounds remain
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

The Surfboard native module also uses private Qt APIs, which hold only for the Qt
it was built with. The Qt dependencies stay unversioned, so a Qt update never
blocks `pacman -Syu`. Instead the package records the upstream versions of
Qt6Core, Qt6Quick and Qt6WaylandClient in `qt-versions.json`. Before starting
Quickshell, the launcher compares them with the installed libraries (the version
suffix of each `lib<name>.so.6` under `LD_LIBRARY_PATH`, then `/usr/lib`). On a
mismatch it does not start, and the dock shows "Folder stacks need a rebuild:
surfboard was built with Qt X, and Qt Y is now installed." The dock itself keeps
working; rebuild and reinstall the package to restore stacks. Qt package-release
rebuilds keep the same upstream version and pass. A library it cannot find or
read a version from is not reported.

## Development

Install `quickshell` from pacman; the checkout uses it too. From the checkout root:

```sh
scripts/stacks-run.sh --check
scripts/stacks-run.sh --folder ~/Downloads --view fan
```

`stacks-run.sh` builds the native module when needed. Cargo alone still builds
only the dock and its existing companions; packaging explicitly builds stacks.
`SURFBOARD_QUICKSHELL` overrides the Quickshell command or path; its Qt
compatibility is the caller's responsibility. `SURFBOARD_STACK_TEST_LAUNCHER`
remains a host test hook.

When `bun` comes from `~/.bun` rather than pacman, build with `--nodeps`, which
also skips installing the other makedepends and dependencies: install new ones,
including `quickshell`, by hand. From `packaging/`:

```sh
makepkg -f -c --nodeps &&
  sudo pacman -U --noconfirm --overwrite='*' surfboard-0.1.0-17-x86_64.pkg.tar.zst &&
  systemctl --user restart surfboard.service
```

Update the file name when `pkgver` or `pkgrel` changes.

## Validation

`makepkg` runs Rust, frontend, Python, Fan layout and native CTest suites.
`scripts/release-check.sh` also checks the development runtime. The opt-in hosted
lifecycle test accepts `STACKS_TEST_LAUNCHER` for installed/staged launchers:

```sh
STACKS_TEST_OUTPUT=eDP-1 STACKS_TEST_LAUNCHER=/usr/lib/surfboard/stacks/launch.py \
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
