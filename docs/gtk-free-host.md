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
| `gio::VolumeMonitor` mounts | `src/mounts.rs`: GIO's Unix monitor (this system has no GVfs) from `/proc/self/mountinfo` and `/etc/fstab` |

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
