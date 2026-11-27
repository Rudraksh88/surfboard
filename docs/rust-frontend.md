# The Rust dock frontend

surfboard-rs is a dock frontend written in Rust. One process draws the dock,
its frosted plate and its name tooltip. The host drives it over the QML
dock's JSON channel ([dock-channel.md](dock-channel.md)) unchanged. This
note is the host's side of the switch: how to select it, what the host
starts and skips, and why each place that assumed the plate and tooltip
helpers was kept, skipped or rerouted.

## Running it

`SURFBOARD_DOCK_FRONTEND=rust` selects surfboard-rs. Any other value, or
none, keeps the QML dock exactly as before (`src/dock_frontend.rs`). The
variable is read once, when the host starts.

The host runs the first of:

1. `$SURFBOARD_RS_BIN`, when set and not empty: a path, or a name looked up
   on `PATH`. If it names no executable file the start fails with that
   error; it never falls back to another build.
2. `surfboard-rs` beside the host's own executable (`target/debug/` in a
   checkout, `/usr/bin` when packaged).
3. `surfboard-rs` on `PATH`.

It starts it as `surfboard-rs --host`, with the host's environment
(Wayland, D-Bus, XDG and the rest, as the QML dock gets it) plus:

- `SURFBOARD_RS_LIVE=1`: surfboard-rs otherwise refuses any Wayland socket
  but its rig's.
- `SURFBOARD_HOST_MAX_LINE=4194304`: the longest line the host sends, as
  the QML dock is told.

stdin and stdout carry the channel; stderr is inherited, so surfboard-rs's
lines land in the host's log (the journal under systemd), as the QML dock's
do. The host's own lines about the process are tagged `[dock-rs]`
(`[dock-qml]` for the QML dock), and it logs
`[dock] frontend: surfboard-rs; …` once at startup.

Lifecycle is the QML dock's (`src/dock_qml.rs`): calls are dropped until
surfboard-rs posts `ready`, then the host resends its state; on exit it is
started again after 250 ms, doubling to 5 s while it keeps dying quickly; a
start that fails (binary missing) is retried the same way and tells the user
once. Reload Dock kills it and it restarts. The host never kills it on its
own exit: surfboard-rs must quit when stdin reaches EOF.

Example, in the parity rig only (a nested KWin; never on the live session,
whose dock already owns the `dock.surfboard.app` name):

```sh
SURFBOARD_DOCK_FRONTEND=rust \
SURFBOARD_RS_BIN=$HOME/dev/surfboard-rs/target/debug/surfboard-rs \
  target/debug/surfboard
```

## What the host skips

With surfboard-rs the host starts neither `surfboard-plate` nor
`surfboard-tooltip` (`DockFrontend::helpers`). Their slots in `build_dock`
stay empty (`spawn_frontend_helper`, `src/main.rs`), and `surface_send` to
an empty slot does nothing: no write, no error, no log line. So every line
the host would stream to them is dropped where it is made, and nothing waits
on them:

- The plate's stdout handshake (`PLATE_MAPPED`, `PLATE_UNMAPPED`) has no
  reader. With no plate to wait for, the host marks the icons stacked at
  startup (`IconStacking::plate_gone`), so `setIconsStacked` follows every
  `ready`. `restackIcons` is never sent.
- The reveal and hide handshakes never involved the helpers: the host waits
  on the dock's own acks and timers (dock-channel.md §5), which stay as
  they are.

surfboard-rs owns what the helpers did: the plate (size, slide, shape,
glass), its exclusive zone (only in the always-visible mode), the tooltip
(placement, fade, gating on `tooltip_enabled` and on being hidden), the
order of its own surfaces, and their blur. dock-channel.md §6 maps each
helper line to the channel data it comes from.

## Per-site decisions

"Keep": unchanged and still needed. "Skip": the line or effect is for a
helper only and is dropped (an empty slot). "Reroute": the data still
matters, and now reaches the dock, which owns it.

| Site | Decision | Why |
| --- | --- | --- |
| Spawning `surfboard-plate` and `surfboard-tooltip` (`build_dock`) | Skip | surfboard-rs draws both |
| Plate stdout reader and icon stacking (`build_dock`, `src/icon_stacking.rs`) | Skip, short-circuit | No stdout: `plate_gone()` at startup, icons stacked from the start; no restack timers, no loop |
| `surfacelost` | Keep | Still retracts the pointer and runs the hide policy (`icon_surface_lost`). The warning no longer says the icons map again above the plate; surfboard-rs re-creates its own surfaces |
| Startup lines to the helpers (`mode`, `shape`, `style`, `outline`, `margin`) | Skip | The same settings reach the dock (`setMode`, `setSurfaceSettings`, `setLayoutSettings`) |
| `layout` → plate `margin`, `zone` | Skip; reroute | The host still keeps `layout.w/h` for pointer mapping and the raw zone. The zone is the dock's own |
| `plate` → plate `size` | Skip; keep `set_plate_size` | The plate width still feeds dodge obstruction and the dynamic edge strip |
| `tooltip` → tooltip helper | Skip; reroute | surfboard-rs draws its tooltip and must gate it itself: hidden dock, `behaviorSettings.tooltip_enabled` |
| Tooltip hides on stack open, reload and hide | Skip | The dock learns each: `stackState`, a restart, `setVisibilityState(true, …)` |
| Visibility stream to the plate (`hidden`, `slidehold`, `slide`, `slidedone`) | Skip | The dock slides its own plate. The reveal/hide state machine, its generations and its timeouts stay (they wait on the dock, never the plate) |
| `apply_settings` → plate `reserve`, `animation` | Skip; reroute | From `behaviorSettings.visibility.mode` and `.animation_ms` |
| `push_tooltip_zone` → tooltip `zone` | Skip; reroute | The dock computes it as `tooltip_zone` does (dock-channel.md §6) |
| Dock mode → plate `mode` (dock menu, Settings) | Skip | `setMode` reaches the dock |
| Settings → `sync_surface_helpers`, `sync_layout_helper` | Skip | `setSurfaceSettings`, `setLayoutSettings` reach the dock live |
| Plate blur shape (`src/plate_blur.rs`, app id `surfboard-plate`) | Keep | Inert with no such window. The same worker publishes the edit dialog's `region` and the thumbnail popup's shape, both still needed. surfboard-rs asks for its own blur |
| Better Blur kwinrc sync (`sync_better_blur_settings`: the squircle and pointed-tooltip keys, the `surfboard-plate` `WindowOverrides` row) | Keep | Inert without those windows. kwinrc is durable user config: switching back to the QML dock needs the rows, and the `surfboard-thumbnailer` and `surfboard-settings-surface` rows are still used |
| Better Blur live preview (`previewDockSurfaces`) | Keep | Harmless, and it drives the plate paint publish above |
| Edge strip (`create_edge_trigger`) and its hole | Keep | Host-owned reveal trigger; the hole follows the dock's `input` and `plate` |
| Minimize geometry (`mingeom`, the anchor surface in `src/wl.rs`) | Keep | Host-owned; the dock only reports rects |
| Thumbnail, menu and stack anchoring (`thumbs_spec_with_tooltip_geometry`, `menu_spec_with_tooltip_geometry`, `stacks.toggle_at`) | Keep | Computed from the dock's offsets and config, never from helper geometry; the output comes from the edge strip's surface |
| Dodge (`refresh_obstruction`, `src/visibility.rs`) | Keep | The plate size comes from the dock's `plate` message |
| Task filter (`src/wl.rs`, app ids containing `surfboard`) | Keep | Any surfboard-rs toplevel stays out of the task list if its app id contains `surfboard` |

## What surfboard-rs must do so the host never stalls

- Read stdin continuously, off its render thread: the host writes on its
  main loop and blocks when the pipe is full. Quit on EOF.
- Post `ready` once per process, when it can take calls.
- Answer every call that carries `reply` (`startVisibilityReveal`).
- Run the reveal: after `setVisibilityState(false, g)` send
  `revealready{g}`, answer `startVisibilityReveal(g, …)` with `true`, send
  `slideprogress` every frame, then `revealfinished{g}`. Without them the
  host warns and forces the reveal after 1.5 s, or finishes it after the
  slide goes quiet, and asks for `startupRescue`.
- Answer every hide, `setVisibilityState(true, g)`, with `hidefinished{g}`,
  also when it lands at once.
- Send `startupdone` (otherwise a 6 s fallback and a warning), and pair
  `startuprevealstarted` with `startuprevealdone` (otherwise the dock is
  held up for 5 s).
- Report `layout`, `plate` and `input`. Without `plate` dodge is never
  ready (`dodge_ready`), so a dodging dock stays hidden, and the edge
  strip has no hole width.
- Report `surfacepointer` enter, motion and leave. Without them auto-hide
  and dodge hide the dock from under the pointer.
- Send only message types the host knows: each unknown one is a log line.
- Re-create its own surfaces after an output loss; sending `surfacelost`
  lets the host drop its pointer state.
