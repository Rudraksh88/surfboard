# Surfboard

A KDE Plasma (Wayland) dock. Native host in **Rust** (GTK4 + gtk4-layer-shell);
the dock surface in **QML** on Quickshell (`stacks/ui/dock/`); the Settings
window in **Svelte** on WebKitGTK 6, in its own process while it is open. The
host owns system integration (window management, launchers, D-Bus); the
surfaces own the UI.

## Status

**M1** — dock shell + WebView + Svelte hello + JS↔Rust bridge.

## KWin permission (required for the task list)

KWin 6.x gates `org_kde_plasma_window_management` behind an allow-list: a client
only sees it if an installed `.desktop` declares `X-KDE-Wayland-Interfaces` and
its `Exec=` canonical path matches the running binary's `/proc/PID/exe`. Without
it the dock runs but shows **no windows**. Install the grant once per build
profile:

```
cargo build
scripts/install-desktop.sh debug     # or: release
./target/debug/surfboard --check-wm   # expect: OK + live window identity fields
```

The same script also grants `zkde_screencast_unstable_v1` to
`surfboard-thumbnailer` (live window thumbnails on grouped-icon hover,
[docs/thumbnail-popup.md](docs/thumbnail-popup.md)). That grant is optional:
without it the popup silently disables itself and everything else works.

`cargo build` also produces `surfboard-klauncher` (klauncher/, Qt/KIO), the
dock's long-lived launch companion. Every app launch, URI open, and desktop
action goes through it: KIO hands the process to the systemd user manager as a
transient `app-….service` in `app.slice`, so launched apps are owned by the
session — never by the dock — and survive dock restarts, crashes, and dev
Ctrl+C. Keep it beside `surfboard` when packaging or copying binaries; if it
is missing, launches fail loudly on stderr (there is no unisolated fallback).

The installer also adds Dolphin's top-level **Add to Dock** service-menu action
for `.desktop` launchers and folders, alone or together (on a folder's empty
space it pins that folder). With the dock running, the same path is available from
a shell:

```
./target/debug/surfboard --pin /usr/share/applications/org.kde.dolphin.desktop
./target/debug/surfboard --pin file:///usr/share/applications/org.kde.kate.desktop
```

`--pin` is a headless client for the dock's session D-Bus control endpoint. The
running dock checks that each input is a local folder or a parseable, installed
desktop launcher, pins those that are (deduplicated, in order) and refuses the
rest: `--pin` prints each refusal with its reason and exits non-zero, and the
dock names them in a notification, as for a drop. Direct clients can call, on
`org.surfboard.Control`, object `/org/surfboard/Control`, interface
`org.surfboard.Control`:

- `PinAvailable(as) -> (as, as, a(ss))`: newly pinned and already-pinned IDs
  (application IDs or folder paths), and each refused target with its reason
  (what `--pin` uses).
- `Pin(as) -> (as, as)`: all or nothing; a target that cannot be pinned
  refuses the whole request with an `InvalidArgs` error, and nothing is
  posted.

## Run (dev)

Folder stacks also need the system `quickshell` package
(0.3.0 or later, built for the installed Qt) and the native module
that `scripts/stacks-run.sh` builds; see
[stacks packaging and development setup](docs/stacks-packaging.md).

The dock surface is QML (`stacks/ui/dock/`); `scripts/stacks-run.sh --check`
builds the native module it loads. A debug host serves the Settings page from
the vite dev server, so for Settings also run Terminal A:

```
cd frontend
bun install
bun run dev       # vite on http://127.0.0.1:5173
```

Terminal B — the dock host:

```
cargo run         # Settings loads DOCK_URL, default http://127.0.0.1:5173
```

Enable **Show menu arrows** in **Settings → Files and menus → Context menus**
to add a tooltip-style pointer to root icon and dock menus. The setting
defaults off, is included in presets, and applies on the next menu opening
without restarting. Submenus keep their native frames. Smooth pointed blur
uses the companion Better Blur DX update described in the
[context-menu notes](docs/context-menu.md#optional-root-menu-arrows).

## Roadmap

- M2 — window management via `org_kde_plasma_window_management` (live tasks, activate/minimize/close)
- M3 — `.desktop` launchers, icons, window↔app matching, grouping
- M4 — MPRIS media controls, StatusNotifier tray
- M5 — embed assets (custom `dock://` scheme), autohide, multi-monitor, theming + plugins
