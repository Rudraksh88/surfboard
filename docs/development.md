# Development

How Surfboard is put together, how to build and run it from a checkout, and
the interfaces other programs can use. User-facing installation is in the
[README](../README.md); the rules for working on the code are in
[AGENTS.md](../AGENTS.md).

## Architecture

The native host is **Rust** (GTK4 + gtk4-layer-shell). The dock surface is
**QML** on Quickshell (`stacks/ui/dock/`), and so is the Settings window
(`stacks/ui/settings/`), in its own process while it is open. The host owns
system integration (window management, launching, D-Bus); the surfaces own the
UI. Helpers beside the host draw the plate, tooltips, menus, dialogs and window
previews, launch apps (`surfboard-klauncher`) and read stack folders
(`surfboard-stack-folder`); an install puts them in `<prefix>/lib/surfboard`
(`/usr` for the Arch package, `/usr/local` from source).

## Building and running from a checkout

Install the dependencies [install.md](install.md) lists for your distribution,
including Quickshell (0.3.0 or later, built for the installed Qt).
Then build the native QML module the dock, Settings and stacks load, and run
the host:

```sh
scripts/stacks-run.sh --check
cargo run
```

[Stacks packaging and development setup](stacks-packaging.md) has the details.

### KWin permission

KWin 6 gates `org_kde_plasma_window_management` behind an allow-list: a client
sees it only if an installed `.desktop` file declares `X-KDE-Wayland-Interfaces`
and its `Exec=` path matches the running binary's `/proc/PID/exe`. On a KWin
that enforces this, the dock runs without the grant but shows **no windows**.
KWin 6.8.2 was seen not to enforce it for unsandboxed clients, so test the
grant on an older KWin. Install the grant once per build profile:

```sh
cargo build
scripts/install-desktop.sh debug     # or: release
./target/debug/surfboard --check-wm  # expect: OK + live window identity fields
```

The same script grants `zkde_screencast_unstable_v1` to `surfboard-thumbnailer`
for the live window previews ([thumbnail-popup.md](thumbnail-popup.md)). That
grant is optional: without it the previews switch themselves off and
everything else works.

### Launching

`cargo build` also produces `surfboard-klauncher` (`klauncher/`, Qt and KIO),
the dock's long-lived launch companion. Every app launch, URI open and desktop
action goes through it: KIO hands the process to the systemd user manager as a
transient `app-….service` in `app.slice`, so launched apps belong to the
session, never to the dock, and survive dock restarts, crashes and a
development Ctrl+C. Keep it beside `surfboard` when packaging or copying
binaries; without it, launches fail loudly on stderr (there is no unisolated
fallback).

## Pinning from other programs

The installer also adds Dolphin's top-level **Add to Dock** service-menu
action for `.desktop` launchers and folders, alone or together (on a folder's
empty space it pins that folder). With the dock running, the same path works
from a shell:

```sh
surfboard --pin /usr/share/applications/org.kde.dolphin.desktop
surfboard --pin file:///usr/share/applications/org.kde.kate.desktop
```

`--pin` is a headless client for the dock's session D-Bus control endpoint.
The running dock checks that each input is a local folder or a parseable,
installed desktop launcher, pins those that are (deduplicated, in order) and
refuses the rest: `--pin` prints each refusal with its reason and exits
non-zero, and the dock names them in a notification, as for a drop. Direct
clients can call, on `dock.surfboard.Control`, object
`/dock/surfboard/Control`, interface `dock.surfboard.Control`:

- `PinAvailable(as) -> (as, as, a(ss))`: newly pinned and already-pinned IDs
  (application IDs or folder paths), and each refused target with its reason
  (what `--pin` uses).
- `Pin(as) -> (as, as)`: all or nothing; a target that cannot be pinned
  refuses the whole request with an `InvalidArgs` error, and nothing is
  posted.

## Tests

```sh
cargo test
node --test stacks/*.test.cjs stacks/*.test.mjs
scripts/stacks-run.sh --check
ctest --test-dir build/stacks-native --output-on-failure
```

Native focus, menus, drag and drop and blur need a real Plasma Wayland
session to confirm; passing builds and tests don't establish them.

## Packaging

`scripts/install.sh` builds Surfboard and holds the one list of what it
installs: the host in `<prefix>/bin`, the helpers and the stacks runtime in
`<prefix>/lib/surfboard`, the KWin grants, the Dolphin service menu and the
`surfboard.service` user unit. `packaging/PKGBUILD` builds the Arch package
from the working tree with it (`makepkg -si` in `packaging/`); packages for
other distributions can do the same ([install.md](install.md), "For
packagers"). The Distributions workflow (`.github/workflows/distributions.yml`)
builds and tests it on Arch, Fedora, openSUSE Tumbleweed, Debian and Ubuntu
from their own packages.

## Compositor effect

The finest glass comes from [Better Blur RX](https://github.com/Rudraksh88/better-blur-rx),
whose D-Bus contract for this dock is its
[docs/surfboard-integration.md](https://github.com/Rudraksh88/better-blur-rx/blob/master/docs/surfboard-integration.md).
The dock asks it for its capabilities and falls back to KWin's own blur
without it.
