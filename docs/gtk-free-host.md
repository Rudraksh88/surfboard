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
