# Context-menu completion plan (ZPR-14 close-out)

Goal: after these slices, the dock's per-app context menu covers everything
KDE's default taskmanager plasmoid offers — minus a short, deliberate skip
list. Reference implementation: `plasma-desktop/applets/taskmanager/`
(`qml/ContextMenu.qml`, `backend.cpp`); a local checkout lives at
`~/Desktop/plasma-desktop/applets/taskmanager/`.

This is the continuation of pin-model **phase 5** ([pin-model.md](pin-model.md)):
each feature below is a menu *contributor* that adds a section to the spec the
frontend assembles per tile. Nothing here changes pins, matching, or storage.

## Already shipped (for orientation)

- Native Qt/Kvantum menu helper (`menu/`, spawned per right-click; spec JSON on
  stdin, picked action id on stdout → `window.__dock.menuResult`).
- Spec item types today: `header`, `sep`, plain items, `disabled`,
  `checkable`/`checked`, named exclusive `radio` groups. **Flat only.**
- Contributors so far: window activate list, New Window, `.desktop` Actions
  (with New-Window label dedupe), pin toggle (`removepin` by id / `pin` by
  app_id), presentation overrides (rename / icon), Minimize all, Close all.

## Plumbing facts (verified)

- `org_kde_plasma_window_management` is bound at **v13..=18** (`src/wl.rs`).
  Everything below fits: `set_state` flags minimized/maximized/fullscreen/
  keep_above/keep_below + capability bits (closeable 0x100, minimizable 0x200,
  maximizable 0x400, fullscreenable 0x800, shadeable 0x2000, movable 0x8000,
  resizable 0x10000, virtual_desktop_changeable 0x20000), interactive
  `request_move`/`request_resize` (since 3), per-window
  `request_enter_virtual_desktop` / `request_leave_virtual_desktop` /
  `request_enter_new_virtual_desktop` (since 8), activities (since 14),
  `send_to_output` (since 15).
- Desktop *enumeration* (ids, names, current) is a separate global:
  `org_kde_plasma_virtual_desktop_management` (same crate,
  `plasma-virtual-desktop.xml`) — not bound yet.
- Per-window commands run on the **main thread**: wl thread snapshots hand over
  window proxies (`ProxyMap` uuid → `OrgKdePlasmaWindow`), and
  `bridge::control(&cmd, &proxies, conn)` issues requests (today:
  Activate/Minimize/Close). New window verbs extend that enum + match.
- Window state travels in `wl::Task` (today only ACTIVE 0x1 / MINIMIZED 0x2 are
  kept) → `pins::TaskDto` → frontend tiles. New checkable menu items need the
  extra state bits and capability bits carried the same way.
- The menu spec is built in `App.svelte` `openMenu(g)` and dispatched in
  `runMenuAction(id)`; ids are namespaced strings (`activate:<uuid>`,
  `desktopaction:<id>`, `pin:*`, `dock:*`).

## Slice 1 — submenu infra in the Qt helper ✅ DONE (2026-07-10)

The helper was deliberately flat: ZPR-11 found a nested QMenu risked the
parent's deactivate-dismiss (helper dismisses on focus-out / Escape / pick).

**Shipped:** a spec item may carry `items: [...]` (recursive) →
`QMenu::addMenu`; result protocol unchanged (leaf ids stay globally
namespaced). The recursive builder (`buildItems`, `menu/main.cpp`) shares
radio/dot groups; submenus get the same translucent/Kvantum treatment.

**Validated on-screen:** QMenu submenus map as `xdg_popup`s parented on the
layer surface and behave natively — hover open/swap, radio + checkbox
indicators, disabled items, Escape closes child only, pick closes all,
click-elsewhere-while-child-open folds everything. The deactivate-dismiss race
is handled: the root suppresses its focus-out dismiss while `openSubmenus > 0`
(tracked via `aboutToShow`/`aboutToHide`), and on child close re-evaluates a
tick later (`submenuClosed()`: folds unless the root is active again, has an
open popup, or is under the mouse). The inline-flatten fallback was NOT needed.

**Danger styling: ruled out** (user call, 2026-07-10). A `DangerStyle`
QProxyStyle palette-tint was built and then removed — plain items everywhere;
the `danger` spec field is not supported. See skip list.

**Known dismissal edge (accepted):** clicking a window's server-side titlebar
buttons (close/min/max) while the menu is open does not dismiss it — SSD
buttons never take keyboard focus, so the helper's focus-out never fires. A
real fix needs a pointer grab (xdg-popup route, decided against) or a
fullscreen input backdrop (rejected: teardown flash). Live with it.

## Slice 2 — window controls + move to desktop (no new deps)

Biggest KDE-parity win per effort; pure Wayland protocol.

- `src/wl.rs`: keep full `state` bitfield on `Task` (not just two bools);
  track `virtual_desktop_entered`/`left` events per window. Bind
  `org_kde_plasma_virtual_desktop_management` and include a desktop list
  (id, name, position, current) in the snapshot (+ a change event → re-push
  tasks so open menus could refresh later if we ever want that).
- `src/bridge.rs` control verbs (all per-window uuid):
  `SetWindowState { uuid, flags, values }` → `set_state` (maximize,
  fullscreen, keep_above, keep_below toggles), `MoveWindow`/`ResizeWindow` →
  `request_move`/`request_resize`, `WindowToDesktop { uuid, desktop_id }` /
  `WindowAllDesktops { uuid }` (leave all) / `WindowToNewDesktop { uuid }`.
- `pins::TaskDto`: add maximized/fullscreen/keep_above/keep_below/on_all_desktops
  + capability booleans + `desktop_ids`. Frontend menu ("More" submenu):
  Move / Resize / Maximize ✓ / Minimize ✓ (per-window; distinct from the
  existing group-wide Minimize) / Keep Above ✓ / Keep Below ✓ / Fullscreen ✓ —
  each gated on its capability bit like the plasmoid (`IsMovable` etc.).
  "Move to Desktop" submenu: All Desktops ✓, one radio per desktop (named,
  current checked), New Desktop — gated on `virtual_desktop_changeable`.
- **Group ambiguity decision (made 2026-07-10):** these per-window sections
  appear only for single-window tiles. Multi-window groups keep bulk actions;
  rich per-window control arrives with the task-thumbnail hover popup
  (ROADMAP backlog 4). Revisit only if that ordering changes.
- Acceptance: toggles reflect real state on open (checkmarks), capability-
  disabled items grayed, move-to-desktop works incl. All/New, `--check-wm`
  optionally prints the desktop list for debugging.

## Slice 3 — MPRIS media controls (new dep: `zbus`)

- Watcher task on the D-Bus session bus: enumerate + track
  `org.mpris.MediaPlayer2.*` names; cache per player: `Identity`,
  `DesktopEntry`, PID (`org.freedesktop.DBus.GetConnectionUnixProcessID`),
  `PlaybackStatus`, `CanControl/CanPlay/CanPause/CanGoPrevious/CanGoNext/CanQuit/CanRaise`.
- Matching (mirror plasmoid `playerForLauncherUrl`): `DesktopEntry` ==
  tile app_id (case-insensitive stem match), else player PID == any window PID
  (we already carry PIDs on tasks). One player per tile; skip section if none.
- Menu section (before New Window, like KDE): Previous / Play-Pause / Next
  (+ Stop only if `CanStop`), each gated on its Can* bit. Commands:
  `MprisCmd { player, verb }` from the frontend via a new bridge command.
- Playback state is read at menu-open time (spec is static per open — fine,
  matches the plasmoid's practical behaviour).
- Deliberately NOT: PulseAudio mute (libpulse dep, stream matching — separate
  decision later if wanted).
- Acceptance: play/pause reflects current status when opening the menu for a
  playing app (test: any MPRIS player, e.g. mpv with mpris plugin, browsers).

## Slice 4 — Places / Devices for file managers (no KDE deps)

- Show only when the app's desktop entry has `FileManager` in `Categories`
  (plasmoid rule). gio exposes categories via `DesktopAppInfo`.
- Places: parse `~/.local/share/user-places.xbel` (XBEL bookmarks; respect
  the `isHidden` metadata, keep file order; `quick-xml` or hand-rolled — the
  format is small). System entries (Home, Root, Network) come from the same
  file.
- Devices: gio `VolumeMonitor` mounts (name, icon, root URI) as a second
  group — our stand-in for Solid.
- Launch: `DesktopAppInfo::launch_uris([place_url])` on pick.
- Menu: "Places" submenu with group headers (Places / Remote / Devices),
  built host-side and shipped to the frontend with the pin/app meta (they are
  per-app_id, cacheable like desktop actions; refresh on menu open is
  host-side cheap).
- Acceptance: Dolphin tile shows user's Places incl. hidden filtered out;
  picking one opens Dolphin at that location; non-file-managers show nothing.

## Slice 5 — Recent Files (KActivities parity)

- Source: kactivitymanagerd's SQLite DB
  (`~/.local/share/kactivitymanagerd/resources/database`), read-only
  (`rusqlite`): `ResourceScoreCache`/`ResourceEvent` equivalent of the
  plasmoid's query — agent = desktop-entry stem, current activity or global,
  recently-used first, top 5. Copy the plasmoid's display heuristics loosely
  (show basename; group "Downloads"-only lists, etc. — optional polish).
- Current activity id: `org.kde.ActivityManager` D-Bus (`zbus` already in from
  slice 3) or accept global-activity results as v1.
- Launch: `DesktopAppInfo::launch_uris([resource_url])`. Optional later:
  "Forget Recent Files" (plasmoid has it; needs KAMD D-Bus call).
- **Expectation, recorded:** browsers (Chrome/Brave/Firefox) do not feed
  KActivities, so they show no recent items — same as the stock plasmoid.
  "Recently visited websites" does not exist on Linux taskbars; browsers'
  static `.desktop` Actions (already shipped) are the platform's jumplist.
- Acceptance: Kate/Dolphin/Gwenview show recent files matching the stock
  plasmoid's list on the same machine; DB absent/locked degrades to no section.

## Skip list (deliberate, with reasons)

- **Danger styling on Close/Quit** — ruled out by the user after seeing the
  plain menu (2026-07-10); the uniform native look wins. The QProxyStyle tint
  approach is in git history (reverted in the slice-1 commit) if ever wanted.
- **Mute** (PulseAudio stream matching — heavy dep, separate call).
- **Shade** (X11-only; plasmoid hides it on Wayland too).
- **No Titlebar / Hide from Screencast** (state bits beyond our bound protocol
  version's XML; revisit on a protocol bump).
- **Activities** (protocol supports since 14; niche — add only on demand).
- **Allow grouping** (grouping is our own model, not KWin's).
- **Menu as xdg-popup** — decided against (ROADMAP Notes): stays a
  layer-window helper.

## Sequencing / session notes

Slices are independent after 1 (2–5 in any order; 2 first recommended — no
deps, biggest win). Each slice = one commit + ROADMAP "Done" entry + this
file's slice marked done. Test rig: headless frontend repros
(vite + chrome + puppeteer, host emulated via `window.__dock`, bridge stubbed
via `evaluateOnNewDocument` to capture menu specs) — see the pattern in
the memory note / previous session's scratchpad scripts. Menu-spec assertions
work without Wayland; protocol slices need the real dock (`cargo run` +
`--check-wm` for identity/desktop debugging).
