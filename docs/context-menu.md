# Context-menu completion plan (ZPR-14 close-out)

Goal: after these slices, the dock's per-app context menu covers everything
KDE's default taskmanager plasmoid offers — minus a short, deliberate skip
list. Reference implementation: `plasma-desktop/applets/taskmanager/`
(`qml/ContextMenu.qml`, `backend.cpp`); a local checkout lives at
`~/Desktop/plasma-desktop/applets/taskmanager/`.

This is the continuation of pin-model **phase 5** ([pin-model.md](pin-model.md)):
each feature below is a menu *contributor* that adds a section to the spec the
frontend assembles per tile. Nothing here changes pins, matching, or storage.

## Optional root menu arrows

**Settings → Files and menus → Context menus → Show menu arrows** controls
`menus.arrows`. It defaults off for existing configurations and new installs,
persists with other menu settings, and participates in presets and baseline
restoration. Changes apply on the next menu opening in the resident helper;
no rebuild or restart is needed. There is no compile-time feature flag.

Only root specs with `kind: "icon"` or `kind: "dock"` receive pointed frames.
Submenus remain native QMenus, and settings controls and other applications
are unaffected. The host reads the current setting for each request and sends
arrow geometry only when enabled. Disabled menus perform no arrow tracking or
pointed-mask drawing. The native-style adapter is installed lazily on the first
pointed menu and leaves subsequent unmarked menus on their native path.

The body remains anchored to the icon's rest center (or the dock background
click). `arrowOffsetX` starts at the icon's visual center; token-checked
`{op:"anchor", token, arrowOffsetX}` updates move only the arrow as zoom
relaxes. Dock background arrows stay at the clicked x. The rendered center is
clamped away from the body's rounded corners after screen-edge placement.
Anchor updates neither rebuild the action snapshot nor reopen the menu.

Screen-edge placement keeps the body, not the surface, 10px from the screen's
sides and top. A root with a shadow margin lets that margin run off the screen,
and its layer-shell margins then go negative. Before 2026-11-25 the surface
was kept on screen, so Rancho's 74px margin held the body 74px in at the row's
ends. With magnification off, the arrow then stopped at the body's corner, to
one side of the first and last icons' centres (`docs/qml-dock-port.md`, "Menus
at the row's ends").

Known limitation (2026-11-25, pre-existing): at the row's right end, a pointed
root's submenu (More, Move to Desktop) slides back over the root at the
screen's edge instead of opening to its left. An unpointed root's submenu flips
correctly. The cause lies in Qt/Kvantum's popup placement for the pointed root
and is not diagnosed yet.

Specs retain their legacy `bottom` and additionally carry `tooltipBottom`.
When arrows are enabled the host converts the latter using the same geometry helper
as thumbnails: floating margin, zoom-dependent baseline, user tooltip offset,
and all four tooltip arrow shape parameters. The Qt surface remains at
exclusive zone -1. Its 1px outer path inset and rounded tip fillet match the
thumbnail path, so their visible tips share the same screen Y. Screen bounds
still constrain menus that would otherwise extend off screen.

The optional frame uses one continuous rounded body/arrow path, with the
thumbnail's fill and dual outlines as defaults. When the active Kvantum theme
provides custom menu background, outline, radius and top-inset values (as
Rancho does), the frame reads those values. A theme with
`menu_outline_style=glass` gets a glass body painted with the Grid panel's
painter (`stacks/native/tooltippaint.cpp`) from its `menu_glass_*` keys, with
the ring inside the edge and the glow bending into the pointer, so the root
matches the Kvantum submenus; `menu_squircle_k` shapes the corners. A theme
with a rendered menu shadow (`menu_shadow_radius` > 0) makes the root reserve
Kvantum's shadow margin round its body and cast the same shadow into it;
without one the surface is the body, as before. With `menu_shadow_compositor`,
Kvantum's menus have their shadows drawn by the compositor and their offsets
limited to the depth alone; the root still casts its own (it follows the
pointer) with the same offsets, in a margin as deep as the shadow reaches,
the blur plus the larger offset. The root's width limits (`kMenuMinWidth`,
`kMenuMaxWidth`) are for its body, the margin being added on both sides, and a
submenu's maximum width likewise leaves out the margin Kvantum reserves in its
surface; the app header's minimum width keeps its left padding on the right
too. The root paints its body on whole device pixels, as Kvantum places a
menu's edges (`DockMenu::deviceBox`): the shadow margin and the 1px body inset
are rounded at the device scale, and the ring is a whole number of device
pixels wide with its opacity reduced to match, so that at a scale of 1.5 its
ring and rim are as crisp as a Kvantum menu's rather than spread over two
pixels; the inset published to the blur effect is rounded the same way. Item
painting, keyboard navigation, checks, headers and submenu behavior continue
through the native style. Vertical item padding is measured inside the body's
1px outline inset (and the shadow margin), with the arrow's height reserved
separately below it. Side padding uses Kvantum's native shadow-free horizontal
margin plus that same outline inset and shadow margin, independently of the
theme's top padding.
Custom frame values are read when the resident helper first creates a pointed
menu; restart the dock after editing them. Both vertical margins use
`menu_top_inset` (clamped to 4–32px), rather than a separate bottom-inset value.
The painted silhouette supplies the input region.
The separate blur region carries a full-width body rectangle and a narrow
rectangle in the bottom arrow band, like the thumbnail popup's metadata. Its
half-pixel centre tracks the clamped painted arrow; the region bounds cover the
whole surface, including a one-pixel marker band when arrow height is zero.

The compositor effect, [Better Blur RX](https://github.com/Rudraksh88/better-blur-rx) (since its commit `05cc789`),
recognises that geometry only on non-popup `surfboard-menu` root surfaces.
It expands the coarse region and applies the existing antialiased pointed
mask, using the menu radius and an inset the helper publishes on every
pointed show (`setSurfaceShape` on the `surfboard-menu@dock` key, which only
the layer-shell root carries): the frame's 1px plus the shadow margin, each
on whole device pixels at the scale the root paints at
(`PointedMenu::surfaceBodyInset`). That is the window's own ratio, 1.5 on a
1.5 output, where the screen's is the rounded-up 2: rounded at 2, a 74px
shadow gave 75 where the body starts at 113 / 1.5, and the mask reached half a
device pixel past the ring, which the effect's refraction made visible. So
the root republishes the inset when it first paints at a scale other than
the one it was published at, and waits for KWin to take it before that
paint's buffer is committed, so no frame is shaped by the old inset; a show
publishes at the last root's scale. It
publishes the corners' superellipse exponent too, for the root and (on the
bare class key, kind `inherit`) its submenus. The body radius
uses the effect's **Menu radius**, as native menus do; it should match the
Kvantum theme. Arrow dimensions come from the shared tooltip settings. Native
submenus and root menus with arrows off cannot match the metadata contract.
No application-class-wide pointed override is installed. Better Blur RX
is required for smooth pointed blur; ordinary builds of KWin cannot represent
antialiased edges through the integer Wayland blur region alone.

The pointed shader evaluates the arrow curves only near their bounding box.
Its padded evaluation area includes derivative neighbours so clipping that
work cannot change edge coverage. It reuses the existing blur cache and final
mask pass. An isolated GPU comparison on an AMD Radeon 880M at 150% scale
measured approximately 55µs before and 14.5µs after for a 510×594 mask; all 192
tested combinations of scale, arrow height, offset, and feather were pixel
identical. These are mask timings, not total menu latency.

The marked root uses Kvantum's detached-menu geometry via
`WA_X11NetWmWindowTypeMenu`, while keeping its Wayland layer surface. This also
removes the native shadow inset from row painting: Kvantum restores outlines
over separators and hovered rows, and using its old inset there would draw
stray vertical edges inside the pointed body. That geometry is the whole
surface, so the root also publishes its body (inside the shadow margin,
`bodyInset` and the pointer) as the `_kv_menu_body` property, a `QRect` in its
own coordinates. Kvantum reads it only to place and round a highlight
(`drawMenuHighlight`), so that `menu_highlight_concentric` nests the
highlight's corners in the body's; its outline restoration is unaffected.
Submenus retain their native popup geometry and shadows. For a submenu of a pointed root, the helper corrects
the Wayland popup anchor by the difference between Kvantum's parent-shadow
compensation (the style's reported shadow margin for the opening side) and
the root's own shadow margin: nothing when the root casts the theme's
rendered shadow in the same margin. With `menu_shadow_compositor`, Kvantum
reserves and compensates for no margin, its menus' shadows being drawn by the
compositor outside them, while the root keeps its own margin (its shadow
follows the pointer, which compositor shadow tiles can't); the submenu is then
drawn in by that margin. This preserves
the theme's configured overlap without pulling the submenu too far inward.
Vertical alignment, popup direction and compositor screen constraints remain
as supplied by Kvantum. The original anchor is restored on hide so reopening
cannot accumulate an offset. Native parents and deeper submenus need no
correction. The root remains a layer surface and submenus remain `xdg_popup`s.

Standalone helper checks cover both runtime modes in the same binary:

```sh
cmake -S menu -B /tmp/surfboard-menu-test -DSURFBOARD_MENU_TESTS=ON
cmake --build /tmp/surfboard-menu-test --parallel
ctest --test-dir /tmp/surfboard-menu-test --output-on-failure
```

For direct helper clients, `kind` and an `arrow` object are required in the
request, with `bottom` already normalized by the host. Legacy specs
retain their native frames. The offscreen checks cover native submenu scope,
last-row clearance, arrow pixels, extreme geometry, stale tokens and stable
layout during anchor updates. Live acceptance additionally checks blur and
pointer travel from a zoomed icon into the root and its native submenus.

## Tooltips beside an open menu

While an icon or dock-background menu is open, dock tooltips show only where
nothing covers them, as they do beside an open Fan or Grid
([stacks-plan.md](stacks-plan.md), "Dock stays live over an open stack") and
unlike the thumbnail popup, which hides all of them. Before this change the
dock's tooltips kept appearing behind the menu.

The helper sizes and places the menu, so it reports what the menu covers. The
frontend adds `tooltipHeight`, the label body it measures, to icon and dock
specs; the host turns it into `tooltipTop`, the top of the tooltip band as a
margin from the true screen edge (tooltip arrow tip from the shared anchor
conversion, plus the arrow height and that body), in both frame modes. The
helper then prints `{"token","zone":[[left,right],...]}` on stdout: one span in
px from the screen centre for each visible menu surface whose painted body ends
below `tooltipTop`. That is the root, measured without Kvantum's shadow padding
when it is not pointed, and every open submenu, without its shadow. A report
goes out when the root shows and again whenever a submenu shows, hides, moves
or resizes, deduplicated and coalesced to one per event-loop turn. A closed menu
reports nothing more; its result line still follows. Direct helper clients that
send no `tooltipTop` get every surface counted.

The host forwards zone lines to `window.__dock.menuZone(zone, token)` and never
treats them as results. The frontend (`lib/tooltip-zones.js`) keeps the spans
only for the menu `menu.token` names. From the right-click until the first
report the menu counts as covering the whole band, so the clicked icon's
tooltip hides at once instead of lingering under the translucent menu. A
tooltip within 8 px of any span, or of an open stack's zone, stays hidden. Closing
the menu clears the spans.

Submenu positions rely on Qt tracking the compositor: Qt places the root layer
surface at its own (0, 0) and each `xdg_popup` at its parent's Qt position plus
the offset from `xdg_popup.configure`, flips and slides included, so a
submenu's offset from the root is its offset on screen. Verified in the
headless rig (`~/dev/surfboard-grid-rig`, runs `mz-probe3`, `mz-probe4`,
`mzd-1`; 2026-09-29) at 1920x1200 logical, scale 1.5, Kvantum Rancho:

- A 12-row submenu from a low row was slid up by KWin from Qt's requested
  y 122 to 6 (spontaneous move after the configure); the reported span
  1078 to 1173 matched the painted pixels (1078.0 to 1173.3). Near the right
  screen edge the submenu slid left over the root: reported 1815 to 1910,
  painted 1815.3 to 1910.7. A submenu of the top row ended 213 px above the
  screen bottom, above the band top of 152, and was left out.
- A native (arrows off) root reported 840 to 1080; its body painted 840 to
  1080 and its soft shadow reached 836.7 to 1083.3.
- The real debug dock with twelve folder pins and the user's config: a
  right-click on the third tile sent a hidden tooltip 7 ms later and the zone
  [-361, -101] after 124 ms. The five tiles under or within 8 px of it kept
  their tooltips hidden, the seven beyond showed theirs, and all returned
  after the dismissal. A background menu right of the row hid only the last
  tile's tooltip. Screenshots show the far tooltip beside the menu and nothing
  behind it.

The rig has no input devices, so KWin refuses a grabbing popup there
(`popup_done` at once); the probe opened submenus as tooltip-type popups,
which take the same positioner path without the grab. The user verified
grabbing submenus and pointer travel live on package release 36
(2026-09-29).

A helper that dies with a menu open prints no result line. The host now
reports that menu closed itself, with the same empty-id `menuResult` a
dismissal sends, when the helper's stdout reaches EOF; before, the dock kept
the menu's state until the next press on the dock, which kept its tooltips
hidden and blocked the thumbnail popup. Only the current helper's exit counts.
Each spawn is numbered, and a helper replaced after a failed write can exit
after the next menu opened, which is not its menu to close. That exit no longer
clears `menu_open` for the new menu either. A spec that never reaches a helper
(spawn failure, or unreachable after the retry) is reported closed the same
way. In the rig (run `mzd-2`), killing the helper 400 ms into an open menu
closed the menu in the dock 44 ms later; the tooltips under it returned without
a press, and the next right-click spawned a new helper and reported its zone
as before. The user verified it live on package release 37 (2026-09-29).

## Already shipped (for orientation)

- Native Qt/Kvantum menu helper (`menu/`, RESIDENT since the pre-release pass:
  spawned once at dock startup so a right-click skips the ~600ms Qt/Kvantum
  init; NDJSON specs on stdin — a spec opens/supersedes, `{"op":"dismiss"}`
  closes — one `{"token","id"}` report line per closed menu on stdout →
  `window.__dock.menuResult(id, token)`; empty id = dismissed; `{"token","zone"}`
  lines while a menu is open (see "Tooltips beside an open menu"); stdin EOF ends
  it with the dock; the host respawns it on demand and keeps a `menu_open`
  token so the visibility manager holds the dock revealed only while a menu is
  actually on screen).
- Spec item types today: `header`, `sep`, plain items, `disabled`,
  `checkable`/`checked`, named exclusive `radio` groups. **Flat only.**
- Contributors so far: window activate list, New Window, `.desktop` Actions
  (including each action's themed `Icon=` when present),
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
- Window state travels in `wl::Task` as the FULL state bitfield (+ per-window
  virtual-desktop ids) → `pins::TaskDto` explodes it into named booleans →
  frontend tiles. `windowSignature` in App.svelte must include any new
  state/capability field, or menu toggles/gating go stale.
- Virtual-desktop list reaches the frontend via `window.__dock.setDesktops` —
  pushed on change AND resent on frontend `Ready` (a change-only push can land
  before `window.__dock` exists on startup/reload and be lost).
- Menu composition is pure and lives in `frontend/src/lib/menu-spec.js`
  (extracted 2026-07-10): section functions (`windowsSection`, `launchSection`,
  `pinSection`, `bulkSection`, …) return item lists, `appMenuItems` stitches
  the non-empty ones with separators — new contributors (slices 2–5) are new
  section functions fed by provider data on the tile, NOT more code in
  App.svelte. The context-aware `dockMenuItems` lives there too; unit tests
  in `menu-spec.test.js` (plain `node --test`). Dispatch of the picked id
  stays in `App.svelte` `runMenuAction(id)`; ids are namespaced strings
  (`activate:<uuid>`, `desktopaction:<id>`, `pin:*`, `dock:*`).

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
and normal root dismissal. The root suppresses its focus-out dismiss while
`openSubmenus > 0` (tracked via `aboutToShow`/`aboutToHide`) so browsing a child
does not collapse the whole tree. The inline-flatten fallback was NOT needed.

**Two-clicks-to-dismiss: FIXED (2026-07-11).** Clicking outside while a child
was open used to close only the child, needing a second click for the root.
Cause: the child holds the popup grab, so KWin consumes the outside click and
sends only the child `popup_done`; the root (keyboard-exclusive layer surface)
stays the active window, so neither `WindowDeactivate` nor `isActiveWindow()`
ever witnesses the click — which is why the earlier child-`WindowDeactivate`
event-filter attempt produced no change. Fix (menu/main.cpp): detect *who*
closed the child. A compositor dismissal (`popup_done` →
`handleCloseEvent`) reaches the popup as a **spontaneous** QCloseEvent
(`DetailMenu::closeEvent` → `g_childPopupDone`); `submenuClosed(byCompositor)`
folds the root exactly then. Two dead ends recorded from the same day:
(1) pointer heuristics — `underMouse()` reads stale-false during hover-walks
because Qt suppresses enter events to non-popup windows while a popup is
active, so a hover-swap could collapse the whole menu; (2) a bare
Close-event check without `e->spontaneous()` — Qt 6's own submenu teardown
also passes through `close()`, so every hover-swap/Escape folded the root.
The original deferred `!isActiveWindow && !underMouse` re-check stays as the
safety net for genuine focus loss while a child was open.

Portability note: `popup_done` becoming a spontaneous widget `QCloseEvent` is
Qt Wayland backend behavior, not an xdg-shell protocol guarantee. It is isolated
to `DetailMenu::closeEvent` and live-verified on the current Qt 6 stack; if a
future Qt release changes that translation, the expected failure mode is the
old two-click dismissal returning, not incorrect action dispatch or menu state.

**Separator/disabled/empty clicks inside the menu: leave to Qt (2026-07-11).**
Decided behavior (user call): clicks on separators, disabled items, or empty
stretches do NOT dismiss the menu. That is what Qt does natively here; a
`mouseReleaseEvent` override that folded the menu on such clicks was built
and reverted same day. The earlier report of separator clicks dismissing the
root after submenu use was the stale-`underMouse()` fold above, not a
separate bug.

**Back-to-back right-clicks across icons: FIXED (2026-07-11, frontend).**
Right-clicking icon B while A's menu was open only dismissed A; B needed a
second right-click. Race: A's helper self-dismisses on focus-out natively
fast, and its empty result is forwarded before the frontend's
`closemenu`/spec messages bump the host generation; meanwhile `openMenu(B)`
is awaiting the recents worker (recents default-on), so the stale
`menuResult('')` runs `closeMenu()` mid-await, bumps `menuOpenGeneration`,
and openMenu's stale-guard cancels B's spec. Final fix: every app and dock menu
(including dock menus opened from a separator) carries a session-scoped token.
The host captures it from the
spec and echoes it with `menuResult(id, token)`; `runMenuAction` rejects any
result that does not name the exact menu still represented by frontend state.
This closes the already-forwarded-result window for all menu types while the
host generation guard continues dropping results that have not crossed into
the WebView yet.

**Dispatch-time freshness (2026-07-11).** After token validation, app actions
re-resolve the current tile by stable render key and app identity. Window
actions intersect current windows with the UUIDs present in the menu snapshot:
surviving targets use fresh state, closed targets disappear, and newly-created
windows cannot inherit or join an older command. Pin/Unpin preserves the
explicit command shown in the snapshot rather than reinterpreting it as a live
toggle; presentation actions require the same stable pin id. The menu remains a
calm visual snapshot while dispatch avoids stale or retargeted behavior.

Current specs use one submenu level. The recursive builder can construct deeper
trees, but their activation/dismissal behavior is not live-validated. Exercise a
three-level synthetic spec before introducing one into the product menu, then
extend the root/child bookkeeping only if that test exposes a real defect.

**Danger styling: ruled out** (user call, 2026-07-10). A `DangerStyle`
QProxyStyle palette-tint was built and then removed — plain items everywhere;
the `danger` spec field is not supported. See skip list.

**Known dismissal edge (accepted):** clicking a window's server-side titlebar
buttons (close/min/max) while the menu is open does not dismiss it — SSD
buttons never take keyboard focus, so the helper's focus-out never fires. A
real fix needs a pointer grab (xdg-popup route, decided against) or a
fullscreen input backdrop (rejected: teardown flash). Live with it.

**Submenu offset (cosmetic, DEFERRED — dead end recorded 2026-07-10):** the
submenu opens with a visible x-gap from the root and sags below the expanding
item's top. Root cause confirmed by experiment: **Kvantum's menu shadow is
padding inside both popup surfaces** — with the shadow disabled in Kvantum the
submenu sits flush against the root (x resolved; a smaller y offset remains).
With the shadow on, three position-compensation mechanisms all failed on
Wayland, the popup stayed exactly where the positioner put it:
1. `PM_SubMenuOverlap` via QProxyStyle — no effect.
2. Relative `move()` on the submenu's `QEvent::Show` — too late, the
   `xdg_popup` is already created/placed and KWin keeps it there.
3. Relative `move()` on the first hidden-geometry pass (pre-show, inside
   `QMenu::popup()`) — still overridden by the positioner placement.
Not worth more time for a cosmetic nit; revisit only if Qt exposes popup
positioner offsets or the shadow moves out of the surface (Kvantum config).

## Slice 2 — window controls + move to desktop ✅ DONE (2026-07-10)

Shipped as designed below (no new deps), live-verified on KWin. Field notes
beyond the design: KWin does not honor a client `set_state(on_all_desktops)`
write — All Desktops works via the leave-every-desktop request path (doc'd
below); the desktop list must be resent on frontend `Ready`; capability bits
belong in `windowSignature` alongside the toggle states. Per-window sections
render only for single-window tiles (group-ambiguity decision).

- `src/wl.rs`: keep full `state` bitfield on `Task` (not just two bools);
  track `virtual_desktop_entered`/`left` events per window. Bind
  `org_kde_plasma_virtual_desktop_management` and include a desktop list
  (id, name, position, current) in the snapshot (+ a change event → re-push
  tasks so open menus could refresh later if we ever want that).
- `src/bridge.rs` control verbs (all per-window uuid):
  `SetWindowState { uuid, flags, values }` → `set_state` (maximize,
  fullscreen, keep_above, keep_below toggles), `MoveWindow`/`ResizeWindow` →
  `request_move`/`request_resize`, `WindowToDesktop { uuid, desktop_id }` /
  `WindowAllDesktops { uuid }` / `WindowToNewDesktop { uuid }`.
  For "All Desktops", use the concrete virtual-desktop request path KWin honors:
  leave every known desktop id so the protocol reports the window as on all
  desktops. To exit all-desktops mode, enter the current desktop. For one
  concrete desktop, clear `on_all_desktops`, enter the target desktop, then leave
  the other known desktop ids.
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
- Implementation caveat: the upstream XML names the
  `virtual_desktop_left` argument `is` (typo), so the generated Rust event field
  may not be called `id`. Match the generated binding, not the intended spelling.

## Desktops and Show in Activities, as KWin's titlebar menu (2026-12-02)

The user asked for the titlebar menu's options (KWin `useractions.cpp`), so
"Move to Desktop" became **Desktops**: All Desktops ✓, a checkbox per desktop
the window is on (`windowtoggledesktop`: enter or leave that one; off its last
desktop KWin puts it on all), "Move to *name*" per desktop (the old
exclusive move, `windowdesktop`), then Add to New Desktop and Move to New
Desktop (`windownewdesktop`, the latter with `leave`: the new desktop is
entered first, then the window's others are left).

**Show in Activities** follows it, as in KWin only while two or more
activities run: All Activities ✓, a checkbox per running activity with its
icon, then "Move to *name*" per activity but the one the window is alone on
(`windowmoveactivity`: enter it, then leave the others; added 2026-12-03). A window with no activity is on all of them (protocol). Per-window
activities come from `activity_entered`/`activity_left` (`wl::Task.activities`,
`TaskDto.activities`); `windowactivity` enters or leaves one,
`windowallactivities` leaves them all (on) or enters the current one (off),
both only on window objects of version 14 or later. The list of activities
is not in the Wayland protocol: `src/activities.rs` reads kactivitymanagerd
(`org.kde.ActivityManager`, `/ActivityManager/Activities`,
`ListActivitiesWithInformation` + `CurrentActivity`) on its own session-bus
thread and re-reads on any of its signals or a restart of the service;
running ones only (state 2), pushed as `setActivities` and resent on Ready.
Its reply is `a(ssssi)` on Plasma 6.8 although introspection says
`a(ssssii)`; both decode.

## Slice 3 — MPRIS media controls ✅ DONE (2026-07-10, live-verified on real players)

Shipped as designed below (first new Rust dep: `zbus` 5, blocking API).
Implementation facts + field notes:

- `src/mpris.rs`: one watcher thread on the session bus. A single
  `MessageIterator` on the connection + two manual `AddMatch` rules
  (`NameOwnerChanged` filtered by `arg0ns("org.mpris.MediaPlayer2")`, and
  `PropertiesChanged` path-scoped to `/org/mpris/MediaPlayer2`) covers add /
  remove / rename and live property updates — no per-player signal streams.
  PropertiesChanged arrives from the *unique* name, so the watcher keeps an
  owner→bus-name map. Property keys are unique across the two MPRIS
  interfaces, so one `apply_props` folds both `GetAll`s and every delta.
  Can* caps default FALSE and only widen from what the player reports — a
  broken/incomplete player hides its section (CanControl stays false) rather
  than exposing verbs that fail. Startup race covered: if a player claims its
  bus name before its properties object is up (initial GetAll fails), the
  owner mapping is still recorded and the first PropertiesChanged from that
  owner re-fetches and inserts the player.
- Concurrency fact (proven live): blocking property calls on the same
  connection the MessageIterator iterates are fine — zbus routes method
  replies to their caller; the iterator only sees (filtered) signals.
- Player list ships whole via `window.__dock.setPlayers` (JSON-compare
  change-only push, resent on frontend `Ready` — setDesktops precedent). It is
  NOT per-window, so `windowSignature` is untouched; the spec is composed at
  open time from the latest push, which is what "playback state read at
  menu-open" needs.
- Matching is frontend-pure in `menu-spec.js` (`playerForTile`, unit-tested):
  `DesktopEntry` vs tile app_id by case-insensitive stem (strips any path and
  a `.desktop` suffix), else player PID == any window PID; first match wins.
  **Field note:** Chromium-family players (Brave, Chromium, youtube-music)
  publish an EMPTY `DesktopEntry` — the PID fallback is the live path for
  them, and their `.instance<pid>` bus-name PID equals the plasma window PID.
- Section (`mediaSection`, between windows and launch, before New Window):
  Previous Track / Play-Pause (label Pause iff status Playing; gated on
  CanPause resp. CanPlay) / Next Track, + Stop only if CanStop.
  `CanControl == false` suppresses the whole section (spec: other Can* are
  then meaningless). Ids: `mpris:<verb>:<busName>` — bus names contain dots
  but never colons, so the verb ends at the second colon.
- Bridge: `Mpris { player, verb }` (verbs previous/playpause/next/stop) →
  `mpris::dispatch`: refuses non-`org.mpris.MediaPlayer2.*` names, then calls
  the Player method on a per-pick thread with a clone of the shared session
  connection (a hung player must never stall the GTK loop; zbus has no
  per-call timeout). If a broken player ever makes repeated clicks accumulate
  blocked dispatch threads, harden this provider with a bounded worker and/or
  explicit timeout around the method call.
- Debug probes (pattern of `--check-wm`): `--check-mpris` (one-shot player
  dump: identity/desktop_entry/pid/status/caps), `--watch-mpris` (streams the
  watcher's snapshots; validated add/change/remove against a scripted fake
  player and real browsers).
- Deliberately NOT: PulseAudio mute (libpulse dep, stream matching — separate
  decision later if wanted).
- Acceptance: play/pause reflects current status when opening the menu for a
  playing app (test: any MPRIS player, e.g. mpv with mpris plugin, browsers).
  Verified headless (puppeteer harness: composition, gating, dispatch; fake
  D-Bus player: watcher lifecycle) AND live on real players (2026-07-10):
  section composition, status labels, and verb round-trips all behave.

## Slice 4 — Places / Devices for file managers ✅ DONE (2026-07-10; live check on real Dolphin = last step before commit)

Shipped as designed below (new dep: `quick-xml`; no KDE deps). Deviation from
the original sketch: the list is NOT shipped with per-app meta — it's global
(identical for every file manager), pushed via `window.__dock.setPlaces`
change-only + resent on Ready, and refresh is change-driven (a `GFileMonitor`
with `WATCH_MOVES` on the xbel — KDE rewrites it atomically via rename — plus
`VolumeMonitor` mount-added/removed/changed), so no menu-open round trip at
all. Only the per-app gate travels with app meta / PinDto:
`is_file_manager` = desktop entry has `FileManager` in `Categories`
(via the already-used freedesktop-desktop-entry crate, not gio). It also
joined `sameDisplayTile` so a late meta arrival can't strand a stale tile.

- `src/places.rs`: XBEL parse (pure fn, unit-tested) + GIO mounts + watch.
  Parser field notes from the real store: `<separator>` elements are device
  *placeholders* (UDI metadata), not visual separators — skipped; `OnlyInApp`
  entries (Kvantum Manager, xdg-desktop-portal-kde, …) are skipped because the
  provider currently ships one global list rather than evaluating entries for
  each file manager. Supporting app-scoped places later requires moving that
  filter to per-app menu composition; it is a deliberate v1 limitation. Empty
  hrefs exist and are skipped; `recentlyused:/`, `timeline:/`,
  `baloosearch:/`, `tags:/` schemes are the plasmoid's Recent/Search groups —
  out of scope here (slice 5 owns recents). Grouping: file/trash/desktop →
  Places, any other scheme → Remote, GIO mounts (non-shadowed) → Devices.
  quick-xml ≥0.37 gotcha: entity refs (`&amp;`) arrive as separate
  `GeneralRef` events that split Text events — accumulate, don't assign.
- Icons: xbel `bookmark:icon` names and mount ThemedIcon names ship as-is;
  the Qt helper gained an `icon` field on leaf/submenu items resolved via
  `QIcon::fromTheme`, absolute path (real stores hold both), or data: URI.
  (Header icons keep their existing data-URI-only path.)
- Menu (`placesSection`, after launch, before pin management): one "Places"
  submenu (icon `folder`) with group headers Places / Remote / Devices, xbel
  order kept within groups, empty groups skipped. Ids: `place:<uri>` — the
  rest of the id after the first colon IS the URI (URIs contain colons).
- Bridge: `OpenPlace { app_id, uri }` → `DesktopAppInfo::launch_uris` on the
  file manager's own desktop entry.
- Debug probes: `--check-places` (one-shot grouped dump), `--watch-places`
  (streams change signals; validated against an atomic rename-over rewrite in
  a scratch `XDG_DATA_HOME`).
- Acceptance: Dolphin tile shows user's Places incl. hidden filtered out;
  picking one opens Dolphin at that location; non-file-managers show nothing.
  Verified headless (puppeteer harness: gating both ways, grouping, icons,
  dispatch; real-xbel parse via `--check-places`); remaining live check =
  icon rendering in the Qt helper + a real Dolphin open.
- Reliability note: keep this "no KDE deps" path as v1, but compare against
  `KFilePlacesModel` during testing. If XBEL/GIO diverges from what Plasma shows
  in real setups, promote this into a small KDE provider helper instead of
  growing compatibility shims in Rust.

## Slice 5 — Recent Files (KActivities parity) — DONE (2026-07-10)

### Recon facts (verified live on this machine, 2026-07-10)

- DB: `~/.local/share/kactivitymanagerd/resources/database`, **WAL mode**;
  a `mode=ro` URI open works while kamd is live (queried repeatedly during
  recon). Tables: `ResourceScoreCache (usedActivity, initiatingAgent,
  targettedResource, scoreType, cachedScore, firstUpdate, lastUpdate;
  PK(activity,agent,resource))`, `ResourceInfo (targettedResource, title,
  mimetype, autoTitle, autoMimetype)`, plus `ResourceEvent`/`ResourceLink`
  (not needed for v1).
- Plasmoid reference (`backend.cpp:296 recentDocumentActions`): query is
  `UsedResources | RecentlyUsedFirst | Agent(storageId) | Type::any() |
  Activity::current()` with `storageId` = desktop-file name minus `.desktop`
  — i.e. exactly our `app_id`. Top 5 valid URLs; label = `url.fileName()` for
  local files, else display string; icon = `KIO::iconNameForUrl`. Upstream
  dynamically classifies the heading as Recent Files / Downloads / Places /
  Connections and appends a Forget action.
- **Agent naming is inconsistent in real data:** this machine has entries under
  both exact desktop ids (`org.kde.dolphin`, `org.kde.gwenview`) and short names
  (`dolphin`, `gwenview`). Exact ids currently contain enough rows for both
  apps, but the short-name population proves a fallback is still useful. Also
  seen: `mpv`, `code`, `dev.zed.Zed`, `/usr/bin/plasmashell` (path-style).
- `targettedResource` mixes absolute PATHS (`/home/user/dev`) and URIs
  (`trash:/`) — paths must be converted to `file://` URIs before launch.
  `ResourceInfo.mimetype` is present but sometimes empty.
- `usedActivity` holds the activity UUID (single activity here). Current
  activity confirmed via `org.kde.ActivityManager /ActivityManager/Activities
  CurrentActivity` (busctl). No `:global` rows observed in UsedResources data.

### Implemented design

- **Settings:** `Config` moved to `src/config.rs` and now carries
  `recent_files { enabled, limit, app_overrides }`. The global default is on,
  the item limit defaults to and is hard-clamped at 10 (`1..=10`), and the
  sparse per-app boolean map overrides the global value (missing = inherit).
  The empty-dock menu exposes the global checkbox, while the Settings Files and
  Menus page owns the 1–10 slider and per-app inherit/show/hide editor. Its
  catalog covers pinned/running apps plus existing rules and accepts an explicit
  desktop app id. Disabled apps are rejected in `main.rs` before any provider
  request or KActivities read occurs.
- **Lazy data flow:** `src/recents.rs` owns one worker thread. Right-clicking an
  enabled app sends only that app id, limit, and an opaque request id. The
  frontend waits at most 120ms before opening without recents; session-nonced
  ids, app-id validation, cancellation, and a menu generation reject stale or
  cross-reload replies. A late result warms the worker cache for next open but
  never reopens or mutates a native menu. Queued obsolete requests collapse to
  the latest, and each superseded requester receives an explicit empty response
  instead of relying on frontend cancellation. After a provider wait, menu
  composition re-resolves the current tile, index, and provider state before
  creating the immutable native-menu snapshot. No global recents push,
  wanted-app set, file monitor, Ready resend, or per-window/task signature
  changes are needed.
- **Cache/invalidation:** entries are keyed by app id, current activity, and
  limit, with a cheap `(mtime,length)` fingerprint of both `database` and
  `database-wal`. Every request resolves the current activity, so switching
  activities cannot leave a stale pushed map. Cache size is bounded to 64
  entries with least-recently-used eviction.
- **Dependency/privacy guards:** the worker uses its own session-bus connection
  with a 75ms method timeout, checks KDE's `what-to-remember=2` privacy setting
  as a hard disable, requires a real database file, opens SQLite read-only +
  query-only/no-create with a 25ms busy timeout, and treats absent service, an
  existing malformed privacy config, locked/missing DB, or incompatible schema
  as an empty section. A missing config/key keeps KDE's default-enabled
  behavior. `rusqlite` uses system libsqlite3 (no bundled copy).
- **Query:** exact `app_id` rows are selected in `lastUpdate DESC` order first.
  Only if fewer than the configured limit survive validation does the final
  dotted component (for example `gwenview`) fill unused slots. URI dedupe spans
  both passes. This preserves Plasma's exact-agent ordering under the cap while
  recovering short-agent rows without letting them displace stock results. Up
  to 100 candidates per pass are considered so missing local files do not
  prematurely starve the bounded 1–10 output.
- **Entry DTO** carries `{ uri, label, icon, detail? }`. URI = path→`file://`
  normalized (else verbatim); label = plasmoid rules (percent-decoded basename
  for local files with a filename, else display form; ignore
  `ResourceInfo.title` like the plasmoid does). Icons use GIO's first
  MIME-specific themed candidate (`content_type_get_icon`, DB mimetype first,
  else guess), which matches Dolphin more closely than a generic fallback. If
  results share a label, each receives a home-abbreviated full location in
  `detail`; remote display details omit query/fragment data and the scheme to
  prioritize host/path information. Detail-bearing menus take a 390px minimum
  width under the existing 420px cap; `DetailMenu` custom-paints medium-weight
  glyph layers inside a hard-clipped 175px region aligned 16px from the right
  edge (Kvantum's native shortcut column can overflow constrained menus). The
  glyph treatment reproduces the dock's macOS-style white-label vibrancy recipe
  in software and caches each row's image for the menu instance's lifetime. Elision
  preserves a complete final component while middle-eliding its prefix,
  retaining both root/host and parent context. A final component over 28
  characters (or wider than the detail budget) falls back to middle-eliding the
  complete detail.
- **Menu** (`recentsSection(g, ctx)`, after `placesSection`, before
  `pinSection`): one submenu, icon `document-open-recent`, with the stable
  app-agnostic label "Recents" (documents, folders, remote URLs, and browser
  sites all fit). Apps without KActivities data naturally have no section.
  Generic recents are explicitly suppressed for `systemsettings` /
  `org.kde.systemsettings`: useful KCM shortcuts remain in desktop Actions,
  while those document-agent rows are unrelated helper/import files. Ids are
  `recent:<uri>`, where the remainder is the full URI.
  Places and Recents now share the generalized `OpenUri` bridge command
  (`openplace` remains a compatibility alias), launching through the owning
  app's desktop entry.
- **Probes**: `--check-recents [app_id …]` — one-shot dump of the exact
  guarded query for given ids. Live-verified against Dolphin and Gwenview: both
  returned ten valid normalized entries; MIME-specific/folder icons follow the
  current icon theme.

### Tests

- Rust unit (fixture DB via rusqlite): exact-first alias fill and URI dedupe;
  nonexistent local files filtered; limit 10; path→URI normalization; remote
  root classification; missing DB / bogus schema; KDE NoApplications and
  malformed-config privacy gates; explicit superseded-request responses; LRU
  cache eviction; System Settings suppression; MIME-specific icon choice;
  duplicate-label path details; old config defaults, clamping, and per-app
  inheritance.
- menu-spec.test.js: section present only with non-empty ctx entry; placement
  after Places, before pin management; id shape; stable Recents heading; and
  optional duplicate-path detail forwarding.
- `recent-requests.test.js`: session-scoped ids, app-id matching, timeout,
  cancellation, late-response rejection, and effective per-app overrides.
- **Live acceptance complete:** Dolphin/Gwenview/Kate-style contents and icons,
  first/cached opens, URI dispatch, global toggle persistence, duplicate-detail
  layout, rapid cross-icon requests, and window/MPRIS changes during menu
  preparation were verified in the running dock. The final native snapshot
  follows the latest state without delayed resurrection or stale anchoring.

### Deferred / stretch (separate decisions, not v1)

- "Forget Recent Files" (plasmoid parity): needs the KAMD forget call
  (KActivitiesStats `forgetResources`; D-Bus surface under
  `/ActivityManager/Resources/Scoring` — verify method before wiring). zbus
  is in place; add only on demand.
- Current-activity signal subscription is unnecessary while queries remain
  menu-driven: every request asks KActivities for the current id and includes
  it in the cache key.
- **Expectation, recorded:** browsers (Chrome/Brave/Firefox) do not feed
  KActivities on many systems, so they may show no recent items — same as the
  stock plasmoid on those systems. If the stock plasmoid shows browser recents
  locally, this slice should pick them up from the same KActivities agent query.
  Do not scrape browser history directly; browsers' static `.desktop` Actions
  (already shipped) remain the platform-safe jumplist surface.
- Reliability note: direct SQLite is a best-effort compatibility path. If schema
  or locking behaviour diverges, move this behind a KDE provider helper using
  KActivitiesStats, matching how the plasmoid asks for the data.

## Skip list (deliberate, with reasons)

- **Danger styling on Close/Quit** — ruled out by the user after seeing the
  plain menu (2026-07-10); the uniform native look wins. The QProxyStyle tint
  approach is in git history (reverted in the slice-1 commit) if ever wanted.
- **Mute** (PulseAudio stream matching — heavy dep, separate call).
- **Shade** (X11-only; plasmoid hides it on Wayland too).
- **No Titlebar / Hide from Screencast** (state bits beyond our bound protocol
  version's XML; revisit on a protocol bump).
- ~~**Activities**~~ — added on demand 2026-12-02 (below, "Desktops and
  Show in Activities").
- **Allow grouping** (grouping is our own model, not KWin's).
- **Menu as xdg-popup** — decided against (ROADMAP Notes): stays a
  layer-window helper.

  **Re-assessed 2026-07-10 (post slice 1–5): verdict KEEP STATUS QUO.**
  New evidence prompting the re-check: submenus are now real `xdg_popup`s
  (parented on the helper's layer surface) and render/blur natively under
  better-blur-dx — the original appearance objection is empirically dead.
  What still kills each alternative:

  - **Path A — root as `xdg_popup` via `zwlr_layer_surface_v1.get_popup`,
    parented on the dock surface.** Wayland protocol objects cannot cross
    client connections, so the popup's parent `xdg_surface` and the popup
    itself must belong to the same client — the menu would have to move
    into the dock's GTK process. That solves the grab serial (the
    right-click serial lives there) and would fix the SSD-titlebar
    dismissal edge, but the cost is the entire menu stack: Kvantum QMenu
    rendering, the detail/vibrancy painting, per-user QStyle — all rebuilt
    in GTK or DOM. It also lands in the `surfboard` window class, which
    better-blur-dx excludes from blur; the slice-1 "submenus blur fine"
    evidence does NOT transfer (those popups belong to the non-excluded
    `surfboard-menu` helper). Effort ≈ 1–2 weeks for a strictly worse
    look. Rejected.
  - **Path B — Qt helper keeps its process, swaps LayerShellQt for
    plasma-shell.** Checked against the installed protocol XML
    (`/usr/share/plasma-wayland-protocols/plasma-shell.xml`, KWin offers
    `org_kde_plasma_shell` v8 per `wayland-info`): there is **no
    `Role::Menu`** — roles are normal/desktop/panel/osd/notification/
    tooltip/criticalnotification/appletpopup — and the protocol has **no
    grab request and no `popup_done`-style event** (its only events are
    auto-hide panel notifications). Dismissal is structurally absent from
    plasma-shell on every KWin version; Plasma's own applet popups dismiss
    client-side via focus-out, same as we do. So path B trades our
    layer-shell positioning (already solved) for zero dismissal gain, adds
    a KWayland::Client or raw-wl binding dep, and loses
    `KeyboardInteractivityExclusive` — the layer-shell feature the current
    focus-out dismissal is built on. Strictly negative. Rejected.
  - **Path C — status quo + harden the SSD edge otherwise.** No mechanism
    exists: Wayland gives no global pointer visibility, the dock only sees
    clicks on its own surface, and a fullscreen input backdrop was already
    rejected (teardown flash). The SSD-titlebar edge stays accepted.

  Net: the one real prize (compositor grab → delete the hand-tuned
  dismissal machinery ~40 lines, fix the SSD edge) is only reachable via
  path A, whose client-identity blocker is protocol-level and whose cost
  is the whole Kvantum/vibrancy stack. Re-open only if a cross-client
  popup/grab mechanism ever lands upstream (e.g. an xdg-popup foreign
  parenting extension) or better-blur-dx grows per-surface include rules.

## Sequencing / session notes

Slices are independent after 1 (2–5 in any order; 2 first recommended — no
deps, biggest win). Each slice = one commit + ROADMAP "Done" entry + this
file's slice marked done. Test rig: headless frontend repros
(vite + chrome + puppeteer, host emulated via `window.__dock`, bridge stubbed
via `evaluateOnNewDocument` to capture menu specs) — see the pattern in
the memory note / previous session's scratchpad scripts. Menu-spec assertions
work without Wayland; protocol slices need the real dock (`cargo run` +
`--check-wm` for identity/desktop debugging).
