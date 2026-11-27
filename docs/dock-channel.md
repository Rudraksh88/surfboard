# The dock channel

The host (`surfboard`) drives the dock surface over one JSON channel on the
surface's stdin and stdout. The QML dock (`stacks/ui/dock/shell.qml`) is one
end of it today; surfboard-rs, selected with `SURFBOARD_DOCK_FRONTEND=rust`
([rust-frontend.md](rust-frontend.md)), must be a drop-in for it. This is
the channel as the code implements it, for whoever writes the other end.
Every claim cites the code. Line numbers are those of the `rust-frontend`
branch at commit f4751ee; they drift, the names do not.

Host side: `src/dock_qml.rs` (process and framing), the `on_dock_message`
closure in `build_dock` (`src/main.rs:1044`–`1659`, one arm per message),
`src/bridge.rs` (the message enum), the visibility manager
(`DockVisibilityManager`, `src/main.rs:5226`, `5773`), `src/stacks.rs`.
Dock side: `stacks/ui/dock/shell.qml` and the components it instantiates.

## 1. Transport

**Process.** The host pipes stdin and stdout and inherits stderr, so the
surface's own stderr lines land in the host's log (the journal under
systemd) (`src/dock_qml.rs:129`; `Command` inherits stderr by default). surfboard-rs runs as `surfboard-rs --host` with the host's
environment plus `SURFBOARD_RS_LIVE=1` and `SURFBOARD_HOST_MAX_LINE`
(`src/dock_frontend.rs:91`).

**Framing.** UTF-8 JSON, one object per line, `\n`-terminated, both ways.

- Host → dock: `{"call": <entry>, "args": [<arg>, …]}`; the one call whose
  result the host reads adds `"reply": <n>` (`call_line`,
  `src/dock_qml.rs:258`). `args` is always an array, possibly empty; every
  argument is a JSON value (strings are JSON-quoted).
- Dock → host: `{"msg": {"type": "<type>", …}}` (`shell.qml:249`), or the
  answer to a `reply` call: `{"reply": <n>, "value": <bool>}`
  (`shell.qml:318`). The QML dock answers every call that carries `reply`,
  with `Boolean(result)`, and ignores calls to entries it does not have
  (`shell.qml:313`–`321`).

**Line limit.** The host's lines are at most `MAX_LINE` = 4 MiB
(`src/dock_qml.rs:27`; `setTasks` carries every window). The limit reaches
the surface as `SURFBOARD_HOST_MAX_LINE`. The QML reader quits when its
buffer passes it (`stacks/native/hostchannel.cpp:15`–`24`), which the host
treats as a crash. The host's own reader has no limit
(`BufRead::lines`, `src/dock_qml.rs:160`).

**Reading the dock.** A reader thread feeds a 256-line bounded channel into
the GTK main loop (`src/dock_qml.rs:159`–`188`). A line that is not JSON,
or has neither `reply` nor `msg`, is dropped silently
(`src/dock_qml.rs:190`–`203`). A `msg` whose `type` is unknown, or whose
fields do not deserialize, is dropped with one stderr line each:
`[bridge] ignoring bad message …` (`src/bridge.rs:348`). Unknown fields are
ignored (no `deny_unknown_fields` on `Command`).

**Writing the dock.** The host writes each line with a blocking
`write_all` + `flush` on the GTK main thread (`src/dock_qml.rs:106`–`120`).
A surface that stops reading stdin fills the pipe (64 KiB) and then
**blocks the host's whole main loop**. A failed write drops the pipe; later
calls are discarded until the surface restarts.

**Serde naming.** `Command` is `#[serde(tag = "type", rename_all =
"lowercase")]` (`src/bridge.rs:14`): the `type` is the variant name in
lower case with no separators (`startuprevealstarted`, `setbehaviorsettings`),
and field names are the Rust names as written (`app_id`, `offset_x`,
`request_id`, `validate_icon`).

## 2. Lifecycle

**Start.** `QmlDock::spawn` (`src/dock_qml.rs:122`) builds the command
(`command`, `src/dock_qml.rs:246`): Quickshell on `ui/dock/shell.qml`, or
surfboard-rs (`src/dock_frontend.rs:69`, `91`). A start that fails is
retried with the backoff below; stderr gets a line per attempt, the user one
notification per distinct error (`src/dock_qml.rs:128`–`150`).

**The `ready` gate.** Until the surface posts `{"type":"ready"}`, the host
drops every call (`send`, `src/dock_qml.rs:107`), `call_icons` sends nothing
(`src/dock_qml.rs:82`) and `call_bool` answers `false` at once
(`src/dock_qml.rs:88`–`92`). On `ready` (`src/dock_qml.rs:204`–`211`) the
host sets the gate, sends `setDockAssets` first, then hands `ready` to
`build_dock`, which resends its whole state (`src/main.rs:1090`–`1151`), in
this order:

1. Releases the reorder lease, closes any thumbnail popup and stack
   (`1094`–`1099`; the stack's close comes back later as `stackState`).
2. `setAppMeta` for the app ids of the last task snapshot (`1101`), after
   clearing what it believes the surface holds.
3. `setPins`, then `setTasks` (forced, even if unchanged) (`1107`,
   `send_pin_state` `3466`–`3467`).
4. `setMode` (`1115`), `setRecentFilesConfig` (`1116`), `setMenuSettings`
   (`1117`), `setStackDefaults` (`1118`), `setThumbsConfig` (`1119`),
   `setSurfaceSettings` (`1120`), `setSystemFont` (`1121`),
   `setLayoutSettings` (`1122`), `setBehaviorSettings` (`1123`).
5. `setIconsStacked` when the icons are stacked (`1125`–`1128`; always true
   with surfboard-rs, see §5).
6. `setVisibilityState(hidden, generation)` (`sync_frontend`, `1129`).
7. `setSlideStall` / `setRevealDebug` when their test variables are set
   (`1130`–`1138`).
8. `setDesktops`, `setPlayers`, `setPlaces` when the host has one
   (`1139`–`1150`).

Send `ready` once per process, when the entries can take calls. A second
`ready` runs all of the above again (and closes popups and stacks).

**Exit and restart.** When the surface's stdout ends, the host clears the
gate, answers every pending `reply` call with `false`, drops the pipe, reaps
the child off-thread and starts a new one after a backoff: 250 ms, doubling
per quick exit up to 5 s, back to 250 ms after a run of 10 s or more
(`src/dock_qml.rs:28`–`32`, `181`–`234`). The new process gets the `ready`
resend above, and `dock_restarted` forgets a lost icon window
(`src/main.rs:1125`, `src/icon_stacking.rs:126`).

**Reload.** `reloaddock` (and Settings' reload) refreshes pins and icons
from disk, hides the tooltip helper, and kills the surface (SIGKILL,
`src/dock_qml.rs:100`); it restarts as after any exit
(`reload_dock_webview`, `src/main.rs:3475`).

**Host exit.** The host does not kill the surface. Its stdin reaches EOF;
the QML dock quits on that (`onDisconnected: Qt.quit()`, `shell.qml:320`;
`hostchannel.cpp:20`). Under systemd the unit's control group is stopped as
a whole (`packaging/surfboard.service:5`). **The surface must exit on stdin
EOF.**

## 3. Host → dock calls

All go through `DockView::call` unless marked; the dock-side handler is the
`entries` table in `shell.qml:276`–`311`. "Ready" means the resend in §2.

### Handshake and stacking

| Entry | Args | Sent from | When | QML |
| --- | --- | --- | --- | --- |
| `setDockAssets` | `{app_icon, stack_arrow}`: `file://` URLs of 512 px PNG masters, or `null` | `src/dock_qml.rs:206` (`DockIcons::assets`, `src/dock_icons.rs:76`) | first thing after every `ready` | `shell.qml:308` |
| `setIconsStacked` | none | `push_icons_stacked`, `src/main.rs:2001` | on Ready once stacked (`1127`); with the QML dock also on the plate's first map (`apply_icon_stacking`, `2013`) | `shell.qml:300`: the icon window may map; the startup reveal waits for it (`Startup.qml:254`) |
| `restackIcons` | none | `apply_icon_stacking`, `src/main.rs:2016` | QML dock only: after a plate re-map, or a lost icon window with the plate up (`src/icon_stacking.rs`). Never sent with surfboard-rs | `shell.qml:301`, `IconRestack.qml:41` |

### State

| Entry | Args | Sent from | When |
| --- | --- | --- | --- |
| `setPins` | `[PinDto]` (`src/pins.rs:200`): `id, kind, app_id, name, icon, desktop_actions[{id,label,icon?}], is_file_manager, single_main_window, name_override, icon_override, icon_error, match_spec, launch_timeout_ms, stack, folder_path, launch_exec?`. Sent with `call_icons`: every `icon` field holding a `file://` or `data:image/` URL becomes a `file://` master PNG URL, or `null` if undecodable (`src/dock_icons.rs:49`) | `send_pins`, `src/main.rs:3391`; via `send_pin_state` | Ready; after every pin change (`pin`, `reorder`, `addseparator`, `removepin`, `setpresentation`, `reloadpresentationicon`, `setmatch`, `pindrop`, dialog edits, D-Bus pinning: callers of `send_pin_state`, e.g. `1432`, `1456`, `784`) |
| `setTasks` | `[TaskDto]` (`src/pins.rs:232`): `uuid, title, app_id, pid, resource_name, process_name, executable, command, cgroup, active, minimized, maximized, fullscreen, keep_above, keep_below, on_all_desktops, closeable, minimizable, maximizable, fullscreenable, movable, resizable, vd_changeable, desktops[], matched_pin_id` | `push_matched_tasks`, `src/main.rs:3242` | each window snapshot (bursts coalesced; skipped when the JSON is unchanged) `1804`; after pin changes; forced on Ready |
| `setAppMeta` | `{<app_id>: {name, icon, desktop_actions, is_file_manager, single_main_window}}`, additive; `call_icons` as above | `send_app_meta`, `src/main.rs:3339` | the first time an app id appears in a snapshot (`1794`); on Ready for the last snapshot's ids |
| `setDesktops` | `[{id, name, position, current}]` (`src/wl.rs:146`) | `src/main.rs:1781` | on change in a snapshot; Ready |
| `setPlayers` | MPRIS player list (`src/mpris.rs`) | `src/main.rs:1708` | on change; Ready |
| `setPlaces` | Places/Devices list (`src/places.rs`) | `src/main.rs:1683` | on change; Ready |
| `setMode` | `"floating"` or `"docked"` | `send_dock_mode`, `src/main.rs:7946` | Ready; `dockmode` from the dock (`1412`); Settings (`2219`, `2266`, `3089`) |
| `setLayoutSettings` | `config::LayoutSettings` (`src/config.rs:406`) | `src/main.rs:1989` | Ready; Settings previews and commits (`3083`, `3141`) |
| `setSurfaceSettings` | `config::SurfaceSettings` (`src/config.rs:221`): plate and tooltip glass, shapes, colours | `src/main.rs:1984` | Ready; Settings (`3082`, `3113`) |
| `setBehaviorSettings` | `config::BehaviorSettings` (`src/config.rs:467`): `launch_animation, hover_delay_ms, thumbnail_dwell_ms, thumbnail_grace_ms, tooltip_enabled, tooltip_offset_px, current_desktop_only, visibility{mode, edge_span_px, edge_span_dynamic, edge_sensitivity_px, reveal_delay_ms, hide_delay_ms, dodge_gap_px, animation_ms, settings_reveal}` | `src/main.rs:2031` | Ready; `setbehaviorsettings` from the dock; Settings (`3084`, `3163`) |
| `setRecentFilesConfig` | `config::RecentFilesConfig` (`src/config.rs:1719`): `enabled, limit, app_overrides` | `src/main.rs:1954` | Ready; `setrecentsenabled` / `setrecentslimit`; Settings |
| `setMenuSettings` | `config::MenuSettings` (`src/config.rs:614`): `arrows, media_controls, places_and_devices`, … | `src/main.rs:1959` | Ready; Settings |
| `setStackDefaults` | `{fan_limit, grid_limit}` | `src/main.rs:1967` | Ready; Settings |
| `setThumbsConfig` | `{single_window, thumbnail_width, thumbnail_height, tile_gap, panel_padding}` | `src/main.rs:1979` | Ready; `setthumbssingle`; Settings |
| `setSystemFont` | `{family}`: the family Pango loads for `system-ui` | `src/main.rs:1997` | Ready |

### Visibility and pointer

| Entry | Args | Sent from | When |
| --- | --- | --- | --- |
| `setVisibilityState` | `hidden: bool, generation: u64` (0 = resync, not a transition) | `sync_frontend`, `src/main.rs:6251` | every hide (`6302`) and reveal request (`6325`) with a fresh generation; Ready with the current one (0 unless mid-transition) |
| `startVisibilityReveal` | `generation, x\|null, y\|null`; x, y are the edge pointer in dock-surface coordinates on an edge reveal (`frontend_reveal_start_args`, `6400`) | `call_bool`, `src/main.rs:6351`; forced as a plain call at `6386` | after `revealready{generation}`; the answer matters (§5) |
| `startupRescue` | `reason`: `"reveal-forced"` or `"reveal-quiet"` | `request_dock_rescue`, `src/main.rs:6394` | when the host had to finish a reveal without the dock (§5) |
| `seedPointer` | `x, y` in dock-surface coordinates | `send_pointer_seed`, `src/main.rs:6855` | the edge strip hands its pointer to the icons (edge reveal, handoff) (`6243`, `6780`, `6831`, `7031`) |
| `pointerLeft` | none | `send_pointer_left`, `src/main.rs:6864` | the host decided the pointer is off the dock (strip leave, a lost icon window, an abandoned seed) |
| `setSlideStall` | `ms` | `src/main.rs:1134` | Ready, only with `SURFBOARD_SLIDE_STALL_MS` (test scaffold) |
| `setRevealDebug` | `true` | `src/main.rs:1137` | Ready, only with `SURFBOARD_REVEAL_DEBUG` |

Dock-surface coordinates: the host maps strip coordinates as if the dock's
surface were `layout.w × layout.h` (the last `layout` message), centred
horizontally and anchored to the screen bottom
(`edge_pointer_as_icon_pointer`, `src/main.rs:6092`). The QML window spans
the screen width (`shell.qml:139`).

### Results and sessions

| Entry | Args | Sent from | When |
| --- | --- | --- | --- |
| `recentFilesResult` | `request_id, app_id, items[]` | `src/main.rs:1949` | answers every `recentfiles`, empty when disabled or the queue refuses (`1160`–`1191`), else from the worker (`738`) |
| `menuResult` | `id, token`; `id` `""` = dismissed | `src/main.rs:3703`, `3788` | the menu helper's result; `""` also when the helper dies with the menu open, cannot start, or never got the spec (`report_menu_lost`, `3786`; callers `3714`, `3741`, `3762`) |
| `menuZone` | `zone, token`: the spans an open menu covers in the tooltip band | `src/main.rs:3686` | menu helper reports while open |
| `thumbEvent` | the thumbnailer's event object: `{event:"hover", token, inside}`, `{event:"pick", token, id}`, diagnostics (`serial`, `created`, `failed`, `closed`, `timeout`); host-made `{event:"exit"}` and `{event:"unavailable", reason}` | `push_thumb_event`, `src/main.rs:4705` | while the popup session that sent it is current (`thumb_gen`), `4683`; `exit` when its helper ends; `unavailable` once if the helper is missing (the dock stops asking) |
| `stackState` | `{open: bool, pin: id\|null, zone: [left, right]\|null}` | `src/stacks.rs:474` | each stack open, show, close and helper loss |
| `dropResult` | `added_pin_ids[], already_app_ids[]` | `src/main.rs:3325` | answers every `pindrop`, `[] []` on failure (`1615`, `1623`) |
| `pinResult` | `already[]` | `src/main.rs:3332` | a stack's Add to Dock / D-Bus pin (`796`, `849`) |
| `launchEnded` | `app_id` | `src/main.rs:1667` | a dock-launched process ended |
| `matchResult` | `{id, error}` | `src/main.rs:3601` | answers `setmatch`. The QML dock has no such entry and ignores it |

## 4. Dock → host messages

Fields are JSON as named; `f64` accepts any JSON number. Host handler lines
are arms of `on_dock_message` in `src/main.rs`. QML senders are listed so
the timing can be copied.

### Startup and visibility

| `type` | Fields | QML sender | Host does |
| --- | --- | --- | --- |
| `ready` | none | `shell.qml:325` (Component.onCompleted) | opens the gate and resends state (§2), `1090` |
| `startupdone` | none | `Startup.qml:186`, one frame after the row settled (also with no tiles) | `set_startup_settled` (`6642`): dodge may now judge obstruction (`dodge_ready`, `6636`) |
| `startuprevealstarted` | none | `Startup.qml:333` | `set_startup_reveal_active` (`6648`): the dock is held revealed until `startuprevealdone`, or 5 s. Ignored while hidden |
| `startuprevealdone` | none | `Startup.qml:191` | `set_startup_complete` (`6667`), reconcile |
| `startuprescued` | `reason: string, gate: string` (both default `""`) | `Startup.qml:80` | one warning line; one toast per host run (`1075`–`1089`) |
| `revealready` | `generation` | `Visibility.qml:118`, `128` | `request_plate_reveal` (`6341`): if still preparing that generation, calls `startVisibilityReveal` |
| `slideprogress` | `generation, p` (0 hidden … 1 shown), `travel` (px, default 0) | `Visibility.qml:218`, per frame | `relay_slide_progress` (`6542`): refreshes the slide deadline; QML dock: the plate follows |
| `revealfinished` | `generation` | `Visibility.qml:270` | `finish_visibility_reveal` (`6495`): edge handoff, input |
| `hidefinished` | `generation` | `Visibility.qml:94`, `275` | `finish_visibility_hide` (`6529`) |

### Geometry and pointer

| `type` | Fields | QML sender | Host does |
| --- | --- | --- | --- |
| `layout` | `w, h` (the surface's size at max zoom), `zone` (resting exclusive zone), `margin` (floating margin) | `shell.qml:382`, on change | `icon_size = (w, h)` for pointer mapping; `set_raw_zone(zone)` for the tooltip's zone. QML dock: plate `margin`, `zone` (`1225`–`1233`) |
| `plate` | `w, h`, `snap: bool` (default false) | `shell.qml:420`, on change, per frame while zoomed | `set_plate_size` (`7351`): dodge obstruction, dynamic strip width. QML dock: plate `size` (`1234`) |
| `input` | `w, h`: the interactive silhouette, centred at the surface's bottom | `shell.qml:428` | `update_icon_input` (`6059`): the edge strip's hole width (`1241`) |
| `surfacepointer` | `inside: bool`, `x, y` (surface coordinates, default 0) | `shell.qml:797`, `856` | first inside = enter, then motion, false = leave (`surface_pointer`, `6902`); drives hide/reveal |
| `surfacedrag` | `inside: bool` | `ExternalDrop.qml:21`, `33`, `38` | a DnD over the dock holds it revealed (`surface_drag`, `7100`) |
| `surfacelost` | none | `IconRestack.qml:36` | one warning line; `icon_surface_lost` (`6891`): pointer leave and hide policy; QML dock: restack per `src/icon_stacking.rs` (`1248`) |
| `reorderdrag` | `on: bool` | `Reorder.qml:116`, `292` | holds the dock revealed during an internal reorder (`1245`) |
| `mingeom` | `rects: [{uuid, x, y, w, h}]` (i32) | `shell.qml:410` | `set_minimized_geometry` per window, relative to the host's 256 px anchor surface on the screen bottom (`1627`, `apply_min_geoms` `3266`, `src/wl.rs:41`) |
| `tooltip` | `visible, cx, w, h, bottom`, `name` (default `""`) | `Tooltip.qml:52`, `80` | QML dock: forwards to the tooltip helper, shown only if `visible && !hidden && tooltip_enabled` (`1269`–`1299`). With surfboard-rs: nothing |
| `dockmode` | `mode: "floating"\|"docked"` | `shell.qml:334` | persists, Better Blur sync, `setMode` back, obstruction (`1405`) |

### Menus, popups, stacks

| `type` | Fields | QML sender | Host does |
| --- | --- | --- | --- |
| `menu` | `spec`: `{token, offsetX, bottom, kind: "icon"\|"dock", tooltipBottom, tooltipHeight, arrowOffsetX?, name?, items}` (`items` from `lib/menu-spec.mjs`) | `Menus.qml:76`, `102` | adds tooltip geometry (`menu_spec_with_tooltip_geometry`, `4896`), names the file manager, writes it to `surfboard-menu`; `menu_open = token` holds the dock revealed (`1300`, `show_native_menu` `3724`) |
| `menuanchor` | `token, offset_x` | `Menus.qml:152` | moves the open menu's arrow when menu arrows are on and `token` is the open one (`1305`) |
| `closemenu` | none | `Menus.qml:134` | asks the helper to dismiss; it answers `menuResult("", token)` (`1323`) |
| `thumbs` | `spec`: `{token, offsetX, arrowOffsetX, bottom, icon, thumbnailWidth, thumbnailHeight, tileGap, panelPadding, windows}` | `Popups.qml:87` | dropped if a stack is showing; else a new popup session (`1326`, `show_thumbs` `4572`) |
| `updatethumbs` | `spec` as above | `Popups.qml:197` | restyles the open popup (`1333`) |
| `thumbanchor` | `offset_x` | `Popups.qml:116` | moves the popup's arrow (`1337`) |
| `closethumbs` | none | `Popups.qml:139` | ends the session (`1340`) |
| `stack` | `id, offset_x, bottom` | `Popups.qml:247` | toggles the folder stack at that anchor; hides the tooltip helper (`1343`) |
| `stackanchor` | `id, offset_x` | `Popups.qml:233` | moves the stack's arrow (`1359`) |
| `closestack` | none | `Popups.qml:78`, `240`; `Interaction.qml:221` | (`1360`) |
| `stackhelper` | `warm: bool` | `Popups.qml:260` | keeps the stacks helper running or retires it (`1361`) |
| `stacksettings` | `id, change: {setting: "view"\|"limit"\|"sort"\|"reversed", value}` | `lib/folder-menu.mjs:86` via `Interaction.qml:70` | updates the pin, closes the stack, `setPins` (`1363`) |
| `openfolder` | `id` | `Interaction.qml:64`, `Menus.qml:219` | opens the folder (`1374`) |

`offsetX`/`offset_x` are logical px from the screen centre; `bottom` and
`tooltipBottom` are logical px from the bottom of the dock surface
(`Menus.qml:40`, `shell.qml:135`). The host converts `bottom` to a margin
from the screen edge as the tooltip sits: `+ round(floating_margin) + (5 if
max_zoom > 1 else 10) + tooltip_offset_px` (`tooltip_screen_bottom`,
`src/main.rs:4769`).

### Apps, windows, pins, settings

| `type` | Fields | Host does (`src/main.rs`) |
| --- | --- | --- |
| `launch` | `app_id` | launches through the KIO companion (`1416`) |
| `launchaction` | `app_id, action` | desktop action (`1420`) |
| `openuri` | `app_id, uri` | opens a place or recent file with the app (`1156`) |
| `activate`, `minimize`, `close` | `uuid` | window control (`1644`, `bridge::control` `src/bridge.rs:482`) |
| `windowstate` | `uuid, state: "minimized"\|"maximized"\|"fullscreen"\|"above"\|"below", on` | as above |
| `windowmove`, `windowresize`, `windownewdesktop` | `uuid` | as above |
| `windowdesktop` | `uuid, desktop, leave[]` (default `[]`) | as above |
| `windowalldesktops` | `uuid, on, desktop?, leave[]` | as above |
| `mpris` | `player, verb: "previous"\|"playpause"\|"next"\|"stop"` | (`1152`) |
| `recentfiles` | `request_id, app_id` | always answered by `recentFilesResult` (`1160`) |
| `pin` | `app_id` | pins, `setPins` + `setTasks` (`1424`) |
| `reorder` | `order: [pin id]` | reorders, the same pushes (`1441`) |
| `addseparator` | `at: index\|null` | (`1465`) |
| `removepin` | `id` | (`1487`) |
| `setpresentation` | `id, name?, icon?: {src, value}, validate_icon` (default false) | (`1502`) |
| `reloadpresentationicon` | `id` | (`1534`) |
| `setmatch` | `id, match_spec?` | answers `matchResult`. Not sent by the QML dock (`1563`) |
| `editpin` | `id, offset_x, bottom, focus` | opens the edit dialog (`1593`) |
| `pindrop` | `uris[], at: index\|null` | pins, answers `dropResult` (`1601`) |
| `setrecentsenabled` | `enabled` | (`1192`) |
| `setrecentslimit` | `limit: u8` | (`1215`) |
| `setthumbssingle` | `enabled` | (`1198`) |
| `setbehaviorsettings` | `settings`: a complete `BehaviorSettings` | (`1204`) |
| `opensettings` | none | (`1385`) |
| `reloaddock` | none | reload (§2) (`1379`) |
| `restartsurfboard` | none | restarts the service (`1382`) |

## 5. Acks, generations and timeouts

What the host waits for, and what it does when the dock never answers.
Nothing on the channel waits without a bound.

**`ready`.** Until it arrives, calls are dropped (§2). There is no timeout:
a surface that never says `ready` gets no state and no reveal, and the host
keeps running.

**Startup.** `startupdone` lets dodge judge obstruction. Without it the
host settles startup itself after 6 s, with a warning
(`arm_settle_fallback`, `src/main.rs:7323`–`7339`). `startuprevealstarted`
holds the dock revealed until `startuprevealdone`, or 5 s
(`src/main.rs:6648`–`6670`).

**Icon stacking.** `setIconsStacked` and `restackIcons` are not answered.
The QML dock's startup reveal waits for `setIconsStacked` (2 s deadline,
`Startup.qml:45`, `254`). With surfboard-rs there is no plate helper: its slot is
empty, `plate_stdout` is `None`, and `plate_gone()` marks the icons stacked
before the first `ready` (`src/main.rs:1875`, `src/icon_stacking.rs:86`),
so `setIconsStacked` follows every `ready`. `restackIcons` is never sent: a
`surfacelost` with no plate up only records the loss
(`src/icon_stacking.rs:99`–`112`).

**Reveal** (generation `g`, from `set_hidden(false)`, `src/main.rs:6261`):

1. Host: `setVisibilityState(false, g)`; phase `Preparing(g)`; a 1.5 s
   timer starts (`6316`–`6338`). The dock enters it in `setState`
   (`Visibility.qml:80`).
2. Dock: `revealready{g}` once its hidden pose has presented (QML: two
   frames, `Visibility.qml:121`–`129`; at once if a hide was still
   running, `115`–`119`).
3. Host: `startVisibilityReveal(g, x, y)` with a `reply`
   (`request_plate_reveal`, `6341`). `true` starts the reveal (QML dock:
   the plate goes up) and arms the slide deadline; `false` returns to
   `Preparing(g)`. A reply that never comes: the 1.5 s timer. The QML
   dock answers `true` only for the generation it is preparing
   (`Visibility.qml:132`–`156`).
4. Dock: `slideprogress{g, p, travel}` per frame, then `revealfinished{g}`
   one frame after landing (`Visibility.qml:247`–`271`).
5. Timeouts. No `startVisibilityReveal` answered `true` within 1.5 s: the
   host warns, sends it again without a reply, raises the plate, and sends
   `startupRescue("reveal-forced")` (`force_plate_reveal`, `6370`). Slide
   deadline `animation_ms + 250` ms, pushed out while `slideprogress` keeps
   coming (`SLIDE_SILENCE_MS` = 250, `src/main.rs:58`): on silence the host
   finishes the reveal itself, warns, and sends
   `startupRescue("reveal-quiet")` (`arm_slide_deadline`, `6456`).

A `revealfinished` that arrives before the `startVisibilityReveal` answer is
remembered and applied with it (`6495`–`6507`). Stale generations are
ignored at every step.

**Hide** (generation `g`): `setVisibilityState(true, g)`; the dock slides
out and answers `hidefinished{g}`, also when it lands at once (cold start,
already hidden, startup not done: `Visibility.qml:88`–`95`). Without the
answer the deadline (`animation_ms + 250` ms, extended by `slideprogress`)
finishes the hide silently (`6456`).

**Menus.** The dock makes the token (`Menus.qml:33`). The host holds the
dock revealed while `menu_open` is that token. Every spec gets exactly one
`menuResult` for its token: the helper's pick, `""` on dismissal, or `""`
from the host when the helper is missing, dies or never got the spec
(`src/main.rs:3714`–`3789`). Only the current token's result matters to the
dock (`MenuSession.isCurrentMenuResult`).

**Thumbnail popups.** The dock makes the token. Each `thumbs` bumps the
host's session generation and kills the previous popup
(`show_thumbs`, `4572`); events from an older session are dropped. A popup
holds the dock revealed while its helper lives; `closethumbs` and the
helper's exit end it, and the exit is reported as `thumbEvent({event:"exit"})`
(`4683`–`4703`). A `thumbs` sent while a stack is showing gets no answer at
all (`1326`–`1331`): close the stack first, as `Popups.qml:76` does.

**Stacks.** The host answers with `stackState` as the stacks helper
reports; an open stack holds the dock revealed.

**Recent files, drops, matches.** Always answered (`recentFilesResult`,
`dropResult`, `matchResult`), with empty results on failure.

## 6. Plate and tooltip, for a frontend that draws its own

With the QML dock the host streams the native helpers lines on their stdin
(`surface_send`, `src/main.rs:7562`). surfboard-rs gets none of them; it
must derive the same from the channel:

| Helper line | Source on the channel |
| --- | --- |
| plate `size w h snap` | its own `plate` message |
| plate `zone`, `margin`, `reserve 0\|1` | its own `layout.zone` / `layout.margin`; reserve only for `behaviorSettings.visibility.mode == "always_visible"` (`VisibilityMode::reserves_space`, `src/config.rs:71`) |
| plate `mode` | `setMode` |
| plate `hidden 0\|1`, `slidehold`, `slide p travel`, `slidedone` | its own visibility state: `setVisibilityState`, `startVisibilityReveal`, its slide |
| plate `animation` | `behaviorSettings.visibility.animation_ms` |
| plate `shape`, `style`, `outline` | `setSurfaceSettings.plate` (`sync_surface_helpers`, `src/main.rs:7572`) |
| tooltip `shape`, `style`, `outline` | `setSurfaceSettings.tooltip` |
| tooltip `zone` | `tooltip_zone(layout.zone, reserves_space, layout.floating_margin, layout.max_zoom, tooltip_offset_px)` (`src/main.rs:4740`) |
| tooltip `tooltip visible cx w h bottom name` | its own tooltip, shown only when not hidden and `behaviorSettings.tooltip_enabled` (`src/main.rs:1269`–`1299`) |

The menu helper and the thumbnail popup place their arrows where the
tooltip's tip is: `tooltip_screen_bottom(tooltipBottom, …)`
(`src/main.rs:4769`); the menu helper reports covering the band up to
`tip + ceil(arrow_height) + ceil(tooltipHeight)` (`tooltip_band_top`,
`src/main.rs:4929`). A frontend's own tooltip should keep its tip there for
the three to line up.
