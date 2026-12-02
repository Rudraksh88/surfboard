# A GTK-free host

The `surfboard` host binary is moving off GTK 4, GLib, GIO, gdk-pixbuf and
Pango; everything it did through them is done in Rust or through the existing
Qt helper processes. The GTK `surfboard-plate` and `surfboard-tooltip` helpers
are out of scope here (they are being replaced separately) and keep GTK.

Why: memory. The host was about 60 MiB (50 PSS, 29 private), plus about 10 MiB
of VRAM/GTT for the GL context GTK made for its one window, the invisible
edge-reveal strip.

## What replaced what

| GTK / GLib / GIO use | Replacement |
| --- | --- |
| `glib::MainContext`, `gtk4::Application` main loop, `spawn_future_local`, `timeout_add_local_once`, `SourceId`, `MainContext::invoke`, `timeout_future`, `future_with_timeout` | `src/rt.rs` on calloop: same calls, same "first poll on the next iteration" and cancel semantics |
| `glib::home_dir`, `user_*_dir`, `system_data_dirs`, `user_special_dir`, `user_name`, `language_names`, `find_program_in_path`, `DateTime::now_local().format` | `src/xdg.rs`, ported from gutils.c / gutilsprivate.c |
| `glib::filename_to_uri` / `filename_from_uri`, `gio::File::for_path` / `for_uri` / `for_commandline_arg` and their `uri`, `path`, `basename`, `uri_scheme`, `parse_name` | `src/uri.rs` (GIO's local VFS: no GVfs here, so other URIs are kept as written, as `GDummyFile` keeps them) |
| `glib::KeyFile` | `src/keyfile.rs`: the same files load or fail, the same values come back |
| `gio::DesktopAppInfo::new` / `from_filename`, `display_name`, `AppInfo::default_for_type` | `src/desktop_app.rs` |
| `gio::content_type_guess(name, &[])`, `content_type_get_icon` | `src/mime.rs`, reading `mime.cache` as xdgmime does |
| `gio::VolumeMonitor` mounts and its change signals | `src/mounts.rs`: GIO's Unix monitor (this system has no GVfs) from `/proc/self/mountinfo` (watched with `POLLPRI`, as GIO's mount monitor watches it) and `/etc/fstab` |
| `gio::FileMonitor` on `user-places.xbel` | inotify on its directory (`src/places.rs`) |
| `gio::DBusConnection` calls and signal subscriptions (notifications, systemd units for early-exit launches), `gio::Subprocess` (journalctl) | zbus on one shared session connection (`notify::session_bus`), `MessageStream` for `PropertiesChanged`, `std::process` on a worker thread |
| `gtk4::Application` (unique name `dock.surfboard.app`, `connect_shutdown`) | the name owned through zbus; a second start leaves, as GApplication's remote instance did; the shutdown hook runs when the strip is closed, as GTK's last window closing ended `run` |
| `create_edge_trigger` (GTK window, gtk4-layer-shell, `DrawingArea` + motion/drop controllers, cairo input region, frame clock ticks and `after-paint`) | `src/edge.rs`: a wlr layer surface on the host's own Wayland connection, same layer, anchor, exclusive zone, keyboard mode, namespace and size; `wl_shm` only (a 1x1 transparent pixel scaled by wp_viewporter, a full buffer only while Settings shows the hint) |
| `gdk::Surface` monitor, connector and scale | `EdgeTrigger::monitor` (xdg-output logical geometry, `wl_output` name) and `scale` (wp_fractional_scale) |
| GDK's activation tokens (`AppLaunchContext::startup_notify_id`) | `EdgeTrigger::activation_token`: the same requests (last press serial, seat, app id), blocking as GDK did |
| `AppInfo::default_for_type("inode/directory")`, `launch_default_for_uri_async` fallback | `DesktopAppInfo::default_for_type`; the fallback fails exactly as GIO's did (same lookup), with GIO's message |
| `AppInfo::launch_default_for_uri` (Settings' Open URL) | `desktop_app::launch_default_for_uri`: the scheme handler's `Exec` with the URI |
| Pango `system-ui` family, `--measure-tooltip` widths | fc-match (fontconfig's own answer, which Pango asked for), harfrust shaping |
| gdk-pixbuf icon masters | resvg, png, zune-jpeg, image-webp (below) |

`src/gio_parity_tests.rs` checks each of these against GLib itself on this
system's real data: every desktop file in `~/.local/share/applications` and
`/usr/share/applications` (loads, values, translations, app lookups), the
default apps for six types, 300 real file names from `~/Downloads` plus
tricky ones, the icon of every MIME type in `/usr/share/mime/types`, the
user directories, the language list, and the live mount list. Only the test
binary links GLib (the crate keeps gtk4 for the GTK helpers); remove the
module with that dependency.

Findings while porting, kept as GLib behaves:

- `content_type_guess(name, &[])` passes a non-NULL empty buffer, which
  sniffs as `application/x-zerosize` at priority 100, so any name with no
  single glob match (none, or several) guesses `application/x-zerosize`.
- GIO's Unix volume monitor lists the mounts present at its start in mount
  path order, and puts mounts that appear later in front.
- For `https://example.com` the dummy file's basename is `.` (GLib's
  `g_path_get_basename("")`).

## Icon masters

`src/dock_icons.rs` renders masters with resvg (SVG, SVGZ) and the image
crate (PNG, JPEG, WebP: the formats the host accepts), shrinking rasters
with the area average copied from surfboard-rs `crates/icons`
(`src/icon_resample.rs`). The master version is now 2, so every cache
regenerates.

Measured against the GTK host's gdk-pixbuf masters in
`~/.cache/surfboard/dock-icons` for the user's 21 pins and the two built-in
assets (`cargo test --bin surfboard -- --ignored --nocapture user_masters`,
premultiplied RGBA, 0-255; `SURFBOARD_MASTER_DUMP=<dir>` writes
side-by-side sheets with the difference x4):

| Source | Icons | Max | Mean | Pixels off by more than 8 |
| --- | --- | --- | --- | --- |
| PNG (the `icon_512x512@2x` exports, `app-icon.png`, two icns exports) | 10 | 2 | 0.12-0.27 | 0 |
| PNG (other icns exports, Glass Icons, `~/.icons`) | 9 | 9-13 | 0.15-0.33 | 0-0.02 % |
| PNG, helium | 1 | 20 | 0.28 | 0.15 % |
| SVG, `assets/stack-close.svg` (no filters) | 1 | 29 | 0.20 | 0.23 % |
| SVG with `feGaussianBlur`: Zephyr `folder.svg` | 1 | 45 | 0.22 | 0.004 % |
| SVG with `feGaussianBlur`: MacTahoe `user-trash.svg` | 1 | 30 | 0.72 | 2.2 % |

None differs visibly: the rasters differ by the shrink filter's rounding at
edges (pixops' fixed-point box against the float area average), the SVGs by
anti-aliasing at edges and, for the two with blurs, resvg's box-blur
approximation against librsvg's along the blurred rims (the trash can's rim
is the largest, 2 % of its pixels by more than 8 of 255; the sheets show it
only in the amplified difference). Masters are 512 px; the dock draws them
at about a tenth of that.

## Linking

`tests/host_links_no_gtk.rs` runs `ldd` on the host binary and fails on any
GTK, GLib, GIO, GObject, Pango, GDK, gdk-pixbuf, cairo, graphene or HarfBuzz
library. The host now needs libwayland-client, libffi, libsqlite3 and libc.
`gtk4-layer-shell` is linked by the two GTK helper binaries themselves
(`#[link]` in their sources, still ahead of libwayland-client in
`DT_NEEDED`), no longer by build.rs for every binary. The image codecs are
used directly because Cargo unifies `image`'s features with the stacks
adapter's, which would link libdav1d into the host.

## Rig evidence

Isolated rig (`RIG_SOCKET=surfboard-rs-rig-1`, runs `nogtk-*` under
`~/dev/surfboard-grid-rig/grid-rig/`), the GTK host (this branch's base,
`d5eac98`, built as `target/baseline/surfboard`) against the GTK-free one,
both debug, same helpers, same QML. The rig scripts are surfboard-rs's,
copied unchanged except: a warm cache (the v2 masters this renderer makes,
beside the copied v1 ones, as the GTK host's runs start with theirs), the
interaction comparer naming QML dock tokens by their counters (the dock
stamps each token family with a millisecond, and two families made a
millisecond apart are not a difference), and an `edgehint` step.

Phase by phase, dock messages and host answers in order (the per-frame
streams counted, as the comparers do):

| Session | QML dock | surfboard-rs |
| --- | --- | --- |
| Interaction (`session-interaction.sh`: popups, menus, Places, wheel, Shift+click) | 14/14 identical | 14/14 identical |
| Visibility, auto-hide (`session-visib.sh`: rest, hover, every mode with a maximized window, the edge reveal and hide, six reveal/exit invariant cycles, edge hold, drag over the strip) | 38/38 identical | 38/38 identical |
| Drag and drop, auto-hide (`session-dnd.sh`: reorder, separator, folder, unpin, drops of a file and an app, drag leaving) | 16/16 identical | 16/16 identical |

The edge strip's hint (Settings tuning span or sensitivity, an `edgehint`
step added to the copied visibility driver) shows and fades the same: the
band's rows match the GTK host's to 5 levels of 255 at one anti-aliased
row. The QML dock's tiles, drawn from v2 masters, differ from the GTK
host's by at most 22 levels at 0.16 % of the crop's pixels, invisible
side by side.

Run to run, two GTK-host interaction runs differ from each other in
`click-popup` and `shift-click`, where the QML dock's own dwell timers decide
whether a popup refresh lands; the first GTK/GTK-free QML pair (cold v2
cache) differed in exactly those two phases and in startup.

With a cold cache the first start renders the masters it lacks on the main
thread (about 2 s for 23 in a debug build, between `setAppMeta` and
`setPins`), as the GTK host did once for its v1 masters; the QML dock then
finishes its startup reveal before the pins arrive, and in auto-hide the
startup messages interleave differently. That happens once per master
version; with the masters cached, startup is identical.

## Host memory

The host process in the rig (`nogtk-mem-qml`, `nogtk-mem-rust`: each host
started twice in one session, alternating, sampled three times 30 s after
start with warm masters; `/proc/<pid>/smaps_rollup`, DRM fdinfo deduped by
`drm-client-id`). Both hosts are debug builds (disk was too short for two
release trees), so the code pages are larger than an installed host's; the
difference between them is the point. MiB:

| Frontend | Host | PSS | USS | RSS | Anonymous | VRAM | GTT | Threads | Mapped libraries |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| QML dock | GTK | 45 | 35 | 99 | 17 | 5.4 | 4.3 | 28-30 | 129 |
| QML dock | GTK-free | 20 | 20 | 23 | 3.3 | 0 | 0 | 23 | 8 |
| surfboard-rs | GTK | 57.5 | 42.6 | 104 | 22.4 | 5.4 | 4.3 | 28 | 129 |
| surfboard-rs | GTK-free | 20.4 | 20.4 | 23.5 | 3.3 | 0 | 0 | 22 | 8 |

(With the QML dock the GTK plate and tooltip helpers share GTK's pages with
the GTK host, so its PSS is lower there than beside surfboard-rs.) The
GTK-free host opens no DRM device at all.

`--measure-tooltip` in the same session, 23 names (the pins' and a few
with punctuation and accents): the family is the same (Adwaita Sans); 12
widths are identical and the rest differ by at most 0.005 px (Pango's
1/1024 px positions against harfrust's float advances).

## Live (2026-11-29)

The release host (`cargo build --release`, with the plate and tooltip
helpers on GTK's software renderer as master has them since 310f1d3) ran as
the user's dock for a session, against the installed rel 140 (the GTK host).
The user checked, all as before: hovers, menus, stacks, a launch from a
pinned app that was not running (activation token, focus, the bounce
ending), a launch into an app already running (Firefox, Konsole: the
early-exit watch ending the bounce), a file opened from a stack, Settings'
Open URL (Updates: GitHub, Source code), a launch storm.

| MiB, PSS + VRAM + GTT | GTK host (rel 140) | GTK-free host |
| --- | --- | --- |
| host | 49.1 (39.1 + 10.0 GPU) | 31.3 (no DRM device) |
| plate / tooltip helpers | 19.3 / 21.5 | 18.3 / 20.2 |
| libraries the host maps | about 129 | 9 |

The dock through it (presshim, `[dock-frames]`, storm included): 19363
hover frames, 119.1 fps, 0.88% late; icons 1.4% vblanks missed.

## Compositor loss (2026-12-02)

GDK ended the GTK host when its display connection broke ("Lost connection
to Wayland compositor", exit 1), so a KWin restart failed the unit and
`Restart=on-failure` brought the whole service back on the new KWin. The
GTK-free host missed that: the edge strip's socket hung up, stayed readable,
and the level-triggered watch re-read it forever (one wayland-backend
`Io error: Broken pipe` line per read, about 500k lines/s at one full core;
journald suppressed 1.9M lines on 2026-12-01). The plate, tooltip, menu and
launcher helpers died with KWin, the host only respawned the QML dock, and
that dock came back on the new KWin without its plate.

The strip now treats a failed read (anything but would-block) as the end of
the connection: it sends `edge::Event::Lost` once and stops watching the
socket, and the host exits 1 so systemd restarts the service, as before.
The window-management thread's connection breaks at the same time and
stays as it was (it logs and ends). Rig: `surfboard-grid-rig/kwinloss`
(a private headless KWin, then SIGTERM or SIGKILL to it and a second KWin on
the same socket). Before: the host was still alive at 3 s, 297 CPU ticks
spent, 1.57M log lines, four helpers defunct. After: exit status 1 right
after the loss, three error lines, no process left.

## Output loss (2026-12-02)

A VT switch takes every output away; KWin then closes each layer surface
(`zwlr_layer_surface_v1.closed`). gtk4-layer-shell had re-created the GTK
strip on its own, so the GTK host lived through it (rel 136 made the plate,
tooltip and icon window come back too). The GTK-free strip turned `closed`
into a quit: the host exited 0 and `Restart=on-failure` left the dock gone
(live, 2026-12-02 20:42:52, on a switch to VT 3).

Now the strip makes itself anew instead (`edge.rs`): on `closed` it ends any
pointer or drag over it, and once an output is up (another one at once, or
the first to come back) it destroys the old surface and maps a new one at
the size last asked for. Its first configure arrives as `Event::Resize`, on
which the host sends the input region again. The host no longer quits on
anything the strip reports (`rt::quit` is gone). Rig `iconglass` step
`outputloss` with `RIG_KWIN_ARGS="--output-count 2"` now records the host's
exit and the outputs while one is off: before, `host exited 0` after the
first disable; after, the strip is made anew on the other output, the dock
answers and hovers. kscreen-doctor's disable does not always take in the
rig (check `gone_outputs`). Losing every output is live only (a VT switch).

The minimize anchor (`wl.rs`, the full-width surface windows name as their
minimized geometry's panel) was closed the same way and never came back,
since well before the GTK-free host: after a VT switch minimize and restore
animated toward KWin's default target until the dock restarted. It is now
made anew on the same terms on the window-management thread (registry
outputs tracked there), and the host takes every anchor the thread
publishes, re-sending each window's geometry against it. Rig trace: six
`set_minimized_geometry` against the first anchor, then eighteen against the
new one after `[wl] minimize anchor made anew`, none against the closed one.
Both waits are on the Wayland socket, no timers: a VT round trip measured
0-10 ms of host CPU live (rel 151).

## What remains

- The GTK `surfboard-plate` and `surfboard-tooltip` helpers keep gtk4 a
  dependency of the crate (and `src/gio_parity_tests.rs` uses it); both go
  when those helpers are replaced.
- The early-exit launch watch's own live test (`real_launch_units`,
  ignored) still starts units on the real user manager and is left unrun;
  the watch itself was exercised live (above).
