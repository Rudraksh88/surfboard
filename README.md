# svelte-dock

A KDE Plasma (Wayland) dock. Native host in **Rust** (GTK4 + gtk4-layer-shell +
WebKitGTK 6); frontend in **Svelte**. The host owns system integration
(window management, launchers, D-Bus); the WebView owns the UI.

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
./target/debug/svelte-dock --check-wm   # expect: OK + live window identity fields
```

The same script also grants `zkde_screencast_unstable_v1` to
`svelte-dock-thumbnailer` (live window thumbnails on grouped-icon hover,
[docs/thumbnail-popup.md](docs/thumbnail-popup.md)). That grant is optional:
without it the popup silently disables itself and everything else works.

`cargo build` also produces `svelte-dock-launcher`, a small GIO-only companion
used for Exec-based desktop actions. Keep it beside `svelte-dock` when packaging
or copying the binaries. Normal application launches, URI opens, and D-Bus
desktop actions remain in the dock process and do not use this helper. If the
companion is missing, the dock executable provides a slower isolated fallback,
so actions continue to work safely.

The installer also adds Dolphin's top-level **Add to Dock** service-menu action
for `.desktop` launchers. With the dock running, the same path is available from
a shell:

```
./target/debug/svelte-dock --pin /usr/share/applications/org.kde.dolphin.desktop
./target/debug/svelte-dock --pin file:///usr/share/applications/org.kde.kate.desktop
```

`--pin` is a headless client for the dock's session D-Bus control endpoint. The
running dock validates that every input is a local, parseable, installed desktop
launcher and deduplicates the complete batch before updating `pins.json`.
Direct clients can call `Pin(as) -> (as, as)` on
`org.dock.svelte.Control`, object `/org/dock/svelte/Control`, interface
`org.dock.svelte.Control`; the returned arrays are newly pinned and
already-pinned application IDs, respectively.

## Run (dev)

Terminal A — Svelte dev server:

```
cd frontend
pnpm install
pnpm dev          # vite on http://localhost:5173
```

Terminal B — the dock host:

```
cargo run         # loads DOCK_URL, default http://localhost:5173
```

A translucent bar anchors to the bottom screen edge and reserves space.
Clicking an icon posts a message the host prints to stdout — proves the bridge.

## Roadmap

- M2 — window management via `org_kde_plasma_window_management` (live tasks, activate/minimize/close)
- M3 — `.desktop` launchers, icons, window↔app matching, grouping
- M4 — MPRIS media controls, StatusNotifier tray
- M5 — embed assets (custom `dock://` scheme), autohide, multi-monitor, theming + plugins
