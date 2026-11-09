# Task thumbnail hover popup (design — ROADMAP backlog 3)

Status: **COMPLETE (2026-07-11).** All four slices shipped and live-accepted
(three acceptance rounds; commits cea0c23, 3879f5a, bf3a500). Kept as the
feature's design record + field notes.

Goal: hovering a grouped dock icon (≥2 windows) shows live per-window
thumbnails (Windows 7/10/11 taskbar style) to activate or close individual
windows. This is the designated resolution of the click-vs-scroll ambiguity
(ROADMAP Notes): grouped-icon left-click toggles the popup, scroll stays cycle,
and the popup becomes the precise per-window surface. It also unlocks the
per-window menu sections that slice 2 deliberately withheld from multi-window
groups.

Reference implementation for the capture stack: the stock taskmanager
plasmoid's window thumbnails (`plasma-desktop/applets/taskmanager/`, local
checkout at `~/Desktop/plasma-desktop/applets/taskmanager/`), which use the
same KWin screencast → PipeWire → `PipeWireSourceItem` chain.

## Verified plumbing facts (probed live on this machine, 2026-07-11)

All of the below was verified with a throwaway Rust probe + a QML consumer
against the running KWin session (recipes in Field notes at the bottom).

- **The desktop-file whitelist works and is instant.** Without a matching
  `.desktop`, neither `zkde_screencast_unstable_v1` nor
  `org_kde_plasma_window_management` appears in the probe's registry. After
  writing `~/.local/share/applications/<name>.desktop` with
  `Exec=<canonical exe path>` and
  `X-KDE-Wayland-Interfaces=zkde_screencast_unstable_v1`, the global appears
  for the *next* connection — no `kbuildsycoca6`, no KWin restart, no relogin.
  KWin matches the `.desktop`'s `Exec=` canonical path against the client's
  `/proc/PID/exe` (same mechanism `scripts/install-desktop.sh` documents for
  the window-management interface).
- **KWin offers `zkde_screencast_unstable_v1` v6** (system XML at
  `/usr/share/plasma-wayland-protocols/zkde-screencast-unstable-v1.xml`).
  `created(node)` is deprecated-since-6 in favor of the `serial` event —
  and the deprecation is earned: observed node ids were reused aggressively
  across runs (111, 100, 96, 98…). Prefer the 64-bit object serial
  (`PipeWireSourceItem.objectSerial` exists to consume exactly that).
- **`stream_window(uuid)` accepts the same uuids `src/wl.rs` tracks.**
  `created` arrives ~100 ms after the request (async in KWin — a client that
  only spins fast roundtrips sees nothing; wait on the event loop).
  A bogus uuid gets an immediate `failed` with a human-readable message
  ("Could not find window id …").
- **Minimized windows stream.** A window that was already minimized
  (`state` bit 0x2 set) produced a stream that reached Streaming state with
  the correct full size in `PipeWireSourceItem`. So the design does NOT need
  a cached-snapshot fallback for minimized windows. One thing eyes must
  confirm during slice testing: that the delivered frames are current content
  (KWin renders screencast targets off-screen) rather than stale/black.
- **N simultaneous streams work.** Two concurrent `stream_window` streams
  from two connections both reached Streaming and rendered concurrently.
  (The plasmoid does this per-group too; KWin tolerates it.)
- **The GStreamer fallback is dead.** KWin's screencast nodes carry
  `object.register = "false"`; `pipewiresrc` (both `path=` and
  `target-object=<serial>`) fails with "target not found" — WirePlumber
  won't link a node it can't see. KPipeWire's `PipeWireSourceStream`
  connects directly to the node id/serial and works. Consumption is
  therefore KPipeWire (or a hand-rolled `pw_stream`) — there is no
  GTK-process alternative, which independently confirms the helper-process
  shape.
- **`PipeWireSourceItem` is a `QQuickItem`** (`QML_ELEMENT`), not a widget.
  The thumbnail helper is a QML/`QQuickView` program, not a QWidget program
  like `surfboard-menu`. LayerShellQt wraps any `QWindow`, so the
  layer-surface positioning pattern transfers unchanged. Properties of
  interest: `nodeId` (deprecated), `objectSerial`, `state`, `ready`,
  `streamSize`, `paintedRect`, `allowDmaBuf`.
- **KPipeWire ships no `Screencasting` client wrapper** (headers checked:
  source/encode/record only). The zkde protocol client is ours to generate:
  `qt6_generate_wayland_protocol_client_sources` is available
  (`Qt6WaylandScannerTools`, qt6-wayland 6.11.1) and
  `QWaylandClientExtensionTemplate` handles the registry bind — same overall
  pattern as LayerShellQt's own implementation. The Rust-side
  `wayland-protocols-plasma` crate only carries protocol v4 (no `serial`
  event), which is fine: Rust never needs to bind screencast at all in this
  design.
- Versions at probe time: kwin/kpipewire/layer-shell-qt 6.7.0, qt6-wayland
  6.11.1. (`org_kde_plasma_window_management` is offered at v20 now; the dock
  binds 13..=18 — unrelated, no action.)
- Cold QML process start is ~0.1 s (`qml6` with a trivial scene, warm cache).

## Decisions

Each decision lists options + a recommendation. These are the user's calls;
recommendations are defaults, not verdicts.

### D1 — Trigger: hover dwell, groups only

- **(a) Hover-intent dwell on grouped icons — RECOMMENDED, shipped.** A
  dedicated dwell (~350 ms, its own constant `THUMB_DWELL_MS`) on tiles with
  ≥2 windows. Note the existing `HOVER_INTENT_MS` is currently 0 (tooltip is
  effectively instant), so the popup needs its own timer, not a reuse of it.
- (b) Click-to-open — originally rejected (collided with click = bulk
  restore/minimize). **Superseded during slice-3 acceptance (user redesign
  #1, 2026-07-11): bulk actions are retired for multi-window groups.**
  Left-click on a ≥2-window tile now *toggles* the popup (open on click,
  close on a second click of the same icon); the popup is the precise
  per-window surface, so restore-all / minimize-cascade no longer exist.
  Single-window tiles keep the classic click = minimize/restore toggle.
  Scroll-cycle and middle-click-close-all are unchanged. Both triggers
  (dwell AND click) are live.

Single-window tiles keep the name tooltip by default; a persisted quick
toggle ("Window previews for single windows", dock menu →
`thumb_single_window` in config.json) extends the dwell trigger to them.
Their click semantics stay minimize/restore regardless of the toggle.

Popup tile geometry is also persisted under `window_previews` in `config.json`:
`thumbnail_width`, `thumbnail_height`, `tile_gap`, and `panel_padding`. The
Settings Preview studio sends normalized changes through the dock frontend in
the replacement spec, and the running QML helper rebinds its context values so
an open popup resizes without a dock or helper restart.

Popup appearance (2026-11-06, see "Appearance" below) is persisted beside it:
`window_previews.glass` (absent: the dock plate's) and
`window_previews.corner_radius`.

Tooltip interplay: while the popup is open the native tooltip is suppressed
(`tooltipVisible = false` path); each thumbnail carries its window title, so
the name information moves into the popup. On dismiss the tooltip may return
naturally via the existing hover recompute.

Icon zoom interplay: magnification stays live (menu precedent). The popup body
anchors to the tile's **rest center** (the same `restRow` centers `mingeom`
uses), so the surface never chases zoom. Its pointer has a separate anchor at
the icon's current visual center: the frontend streams compact anchor-only
updates while magnification moves, and the QML path plus Better Blur DX mask
consume the same final clamped center. When the pointer travels up into the
popup, the arrow follows the icon as zoom relaxes to rest. The `.dock`
mousemove/mouseleave hover model is load-bearing (ZPR-29 field note) and is NOT
restructured — the popup state machine only *observes* hover state from the
existing handlers.

### D2 — Helper shape: spawn-per-open (menu model), placeholder-first

- **(a) Spawn per popup, kill-and-respawn — RECOMMENDED for v1.** The entire
  proven menu lifecycle transfers: spec on stdin, kill previous + generation
  guard on open, session token echo, `menu-session.js`-style staleness
  handling. Measured costs say the persistent variant buys less than it
  seems: process + QML start is ~0.1 s, while the per-open costs that
  dominate time-to-first-frame — `created` at ~100 ms plus PipeWire stream
  negotiation — are paid on every popup open in *either* model (streams must
  not run while no popup is visible; N idle window streams per group would
  keep KWin compositing them constantly).
- (b) One persistent helper (spawn at first hover, live over stdin
  show/hide/update commands) — the recorded upgrade path, not v1. Its real
  win is prefetch: start streams at hover-enter so the dwell expiry shows
  frames already flowing. Costs: a resident QML engine, a second lifecycle
  model to maintain alongside the menu's, crash/respawn supervision, and
  hidden-layer-surface bookkeeping. Adopt only if v1 feels sluggish in use.

Perceived latency is handled UI-side: the popup maps immediately at dwell
with each tile showing the app icon dimmed as a placeholder, and each
thumbnail crossfades in when its `PipeWireSourceItem` flips `ready`. Total
expected placeholder duration ≈ 200–350 ms. KWin's window-open animation
applies to the mapping layer surface, same as the menu (accepted there).

Stream lifecycle in v1 is trivially correct by construction: helper start =
streams start; helper kill/exit = client teardown closes every stream.

### D3 — In-popup interactions

- **Click a thumbnail → activate that window, popup closes.** Result id
  `activate:<uuid>`.
- **Per-thumbnail close button** (× on thumbnail hover, Windows style) →
  `close:<uuid>`, **popup stays open**. The thumbnail's removal is driven by
  the real task stream (see live updates below), not optimistically.
- Middle-click a thumbnail = close (plasmoid/Windows parity, zero UI cost).
  Middle-click on the dock ICON now opens a new window instead (taskbar
  convention; the old close-all moved into the popup — user call, round 2).
- No scroll-to-cycle inside the popup itself — but scrolling the ICON while
  its popup is open keeps the popup up, and each tile carries an `active`
  outline that tracks the cycle live through spec updates (round-2
  enhancement). Scrolling a different group's icon still dismisses.
- Minimize/restore click on a single-window tile dismisses its (opt-in)
  popup: the click completed the action, consistent with activate-picks
  dismissing (user decision left to us, round 2 — flip in `primary()` if it
  feels wrong in use).
- **Qt gotcha (was a live bug):** stacked `TapHandler`s take passive grabs
  and BOTH fire on one release — every ✕ click also emitted `activate:`,
  which dismissed the popup. The tile handler now bails while the close
  button is hovered.

**Result protocol — the one real departure from the menu:** the menu speaks
one result then exits; the popup emits a *stream* of newline-delimited JSON
events on stdout and keeps running until killed or dismissed:

    { "event": "pick",  "id": "activate:<uuid>", "token": t }
    { "event": "pick",  "id": "close:<uuid>",    "token": t }
    { "event": "hover", "inside": true|false,    "token": t }
    { "event": "unavailable", "reason": "..." }  // at startup, before any UI

Every event echoes the session-scoped token from the spec (created by the
existing `createMenuTokenSource` machinery); the frontend rejects events that
don't name the popup its state still represents — the exact
back-to-back-opens hardening the menu needed, inherited for free. Dispatch
re-resolves the current group by render key and intersects uuids via
`resolveOriginalWindows` (`menu-session.js`) so a window closed or retiled
mid-popup can't be retargeted. `activate`/`close` reuse the existing bridge
verbs — no new Rust control paths.

**Live updates while open:** the helper keeps reading stdin after the first
spec line; the frontend sends a fresh spec line whenever the group's window
set changes (task stream reconcile). Removed windows drop their tiles,
new windows get placeholder tiles + streams. If the group empties, the
frontend kills the popup. A stream's own `closed` event immediately returns
that tile to its app-icon fallback; the task stream remains authoritative for
removing the window row, avoiding false removal on capture-only failures.

### D4 — Dismissal: frontend-owned grace timer, no focus games

The popup is a **non-focusable** hover surface:
`KeyboardInteractivityNone`, no grab, no `popup_done` (it's a layer surface,
not an xdg_popup). None of the menu's focus-out machinery applies — and none
of its Qt-Wayland close-event subtleties either. Dismissal is a pointer
problem, and the frontend owns it, because the frontend already owns hover
state:

- Icon hover of a grouped tile starts the dwell; dwell fires → popup opens.
- Pointer leaves the dock (existing `.dock` mouseleave) → start a grace
  timer (~250 ms, `THUMB_GRACE_MS`) instead of closing immediately. This is
  the corridor answer: the gap between icon top and popup bottom is covered
  by time, not by hit-zone geometry — ZPR-29 already proved geometry
  extensions poison the zoom model.
- Helper reports `hover inside:true/false` for its own surface (QML
  HoverHandler). `inside:true` cancels the grace timer; `inside:false`
  restarts it.
- Grace expiry → frontend sends `closethumbs` → Rust kills the helper
  (generation-bumped, menu pattern).
- Hovering a *different* grouped tile while open: retarget = send new spec
  to Rust → kill-and-respawn with the new group (menu behavior for
  back-to-back opens; instant enough with placeholder-first).
  Hovering a single-window tile or empty dock space: normal grace-timer path.
- Hard dismissals, all frontend-driven: any dock click (the bulk action
  still fires), scroll on the icon (cycle wins; popup would be stale),
  right-click/menu open, drag start, external drop activity, edit mode,
  startup/reload. `openMenu` and the drag handlers get one
  `dismissThumbs()` call each.
- Escape: the helper can't see it (never has keyboard focus) — accepted;
  pointer-leave covers it.
- Clicking a non-dock window: invisible to us (no grab), but doing so means
  the pointer already left both surfaces — the grace timer has closed the
  popup. Same accepted class as the menu's SSD-titlebar edge, but with a
  timer backstop the menu doesn't have.

### D5 — Fallbacks

- **`failed` event** (per window): tile falls back to the dimmed app icon +
  title permanently (placeholder just never crossfades); activate/close still
  work. Verified `failed` is immediate and carries a readable message — log
  it, don't surface it.
- **Minimized windows**: stream normally (verified). Render them slightly
  dimmed with a small state glyph so restore-targets read at a glance.
  Live-verify frame freshness during slice 2 (the one probe eyes must do).
- **Global absent** (whitelist not installed, non-KWin compositor, or a
  future KWin change): the helper prints `unavailable` at startup and exits;
  Rust forwards it; the frontend latches the feature off for the session —
  hover shows the tooltip exactly as today. No error UI: the dock's
  behavior without the popup is simply the current, fully-functional dock.
  First-open probing is cheap (~0.1 s helper start), so no startup
  pre-flight is needed.
- **KWin's "hide from screencast" window flag**: those windows presumably
  deliver `failed` or blank frames — either lands in the fallback tile path.
  Note for live testing, no special handling.

### D6 — Whitelist install: extend `scripts/install-desktop.sh`

The helper is its own executable → its own KWin class (blur/rounding wiring
like the menu) → its own `.desktop`. Options:

- **(a) Extend `scripts/install-desktop.sh` — RECOMMENDED.** It already owns
  exactly this concern (writes `surfboard.desktop`, documents the
  Exec-path-matching rule, warns about debug/release path changes). It
  additionally writes `surfboard-thumbnailer.desktop` with
  `X-KDE-Wayland-Interfaces=zkde_screencast_unstable_v1` and
  `NoDisplay=true`, pointing at the helper binary in the same profile dir.
  README gains one line next to the existing whitelist paragraph.
- (b) Dock self-installs the file at startup — rejected: silently editing
  `~/.local/share/applications` from a running app is surprising, and it
  fights the script's explicit debug/release profile handling.
- (c) README-only manual step — rejected: the script exists precisely so
  this isn't manual.

Absence is not an error state (D5): dock runs, popup silently disabled.

## Architecture sketch

    frontend (App.svelte, session helpers reused from lib/menu-session.js)
      dwell/grace state machine, spec composition (uuid/title/minimized/rest-cx),
      token source, event dispatch via existing bridge verbs
        │  toRust {type:'thumbs', spec} / {type:'closethumbs'}
        ▼
    Rust host (main.rs, clone of show_native_menu lifecycle)
      resolve the icon surface's GDK monitor connector, spawn
      surfboard-thumbnailer, spec+updates on stdin,
      NDJSON events on stdout → window.__dock.thumbEvent(json)
        │
        ▼
    thumbnailer/ (C++ + QML, CMake via build.rs like menu/)
      QQuickView + LayerShellQt (Overlay layer, AnchorBottom|Left,
      select the matching QScreen, margins from rest-cx,
      KeyboardInteractivityNone)
      QWaylandClientExtensionTemplate<Screencasting> from generated
      zkde v6 client (qt6_generate_wayland_protocol_client_sources,
      system XML) → object serial → PipeWireSourceItem.objectSerial

Sizing: fixed thumbnail height (~140–160 logical px), per-tile width from
`streamSize` aspect (clamped), horizontal row, title ellipsized under each
tile, total width capped (~screen/2) — beyond the cap, tiles shrink; a
scrolling strip is out of scope for v1. Styling matches the menu's
translucent/Kvantum-adjacent look; helper class goes OUT of the
better-blur-dx excludes, IN Round-Corners Exclusions (menu precedent).

## Slices

1. **Helper skeleton + protocol client.** ✅ DONE (2026-07-11). CMake target
   `thumbnailer/` (build.rs generalized to build both helpers), zkde v6 client
   codegen from the system XML (`PLASMA_WAYLAND_PROTOCOLS_DIR` via the
   PlasmaWaylandProtocols cmake package), `--check-cast <uuid>` probe mode
   (prints serial/created/failed/closed NDJSON, holds the stream `SDT_HOLD_MS`,
   default 5s), desktop-file grant added to `install-desktop.sh` (optional:
   script skips it if the binary isn't built) + README note. Live-verified:
   `ready` v6 / `unavailable` rc 2 without the grant / `serial`+`created` on a
   real uuid / immediate `failed` on a bogus one; the dock's own wm grant
   unregressed. Field notes:
   - `project(LANGUAGES C CXX)` — the qt macro's wayland-scanner half emits a
     `.c`; without the C language cmake silently doesn't compile it (undefined
     `*_interface` symbols at link).
   - `version()` is ambiguous on the extension class (QWaylandClientExtension
     base vs the generated protocol class) — qualify the base.
   - `QWaylandClientExtensionTemplate::initialize()` (protected, callable from
     the subclass ctor) does NOT bind synchronously here — wait for
     `activeChanged` on the event loop (observed near-instant; 1s deadline
     before declaring `unavailable`).
2. **Popup UI.** ✅ DONE (2026-07-11, live-verified 1–6 by eye). QQuickView +
   qrc `popup.qml`; uniform 16:10 tiles (240×150 base, uniform shrink under a
   screen/2 row cap) — PipeWireSourceItem letterboxes within the tile
   (verified), so the popup never reflows on first frames. `WindowModel`
   (QAbstractListModel) syncs replacement specs from stdin by uuid with
   in-place row edits so delegates — and their streams — survive
   title/minimized changes; add/remove/reorder are proper model ops.
   Placeholder app icon crossfades to frames; spec `icon` takes a theme name
   or (slice 3) a data: URI. Close button on tile hover + middle-click close;
   HoverHandler → NDJSON `hover` events; picks echo the token. Field notes:
   - **Minimized windows verified live: frames are current, not stale.** The
     design's one open eye-check is closed.
   - Blur: the popup frosts by default under the user's better-blur-dx setup
     (class not excluded); rounding via our own `radius` — keep the class in
     Round-Corners Exclusions.
   - The placeholder is a micro-flash (~100ms) on healthy streams — by
     design; it exists for slow/failed streams.
   - QML gotchas: an `Image`'s own `source` property shadows an outer
     `source` id (renamed to `pwSource`); `model.rowCount()` doesn't notify —
     use `Repeater.count` for reactive counts. Runtime tiles bind the v6
     `serial` event to `PipeWireSourceItem.objectSerial`; deprecated `nodeId`
     is retained only as a pre-v6 fallback. The standalone `pwview.qml` probe
     still accepts a uint node id (`parseInt`, not `Number`, from argv).
   - Minimized dim updates only via replacement specs — the dock feeds them
     in slice 3 (a standalone pipe test shows it static; expected).
3. **Dock wiring.** ✅ DONE (2026-07-11, three live acceptance rounds).
   - Frontend (App.svelte): `noteThumbHover` hangs off the existing hover walk
     (`applyHoverForTiles` nearest-tile + `resetZoomState`; the ZPR-29
     mousemove/mouseleave model untouched). `THUMB_DWELL_MS` 350 opens on
     grouped tiles (≥2 windows); `THUMB_GRACE_MS` 250 + the helper's hover
     events own the corridor. Hard dismissals: any dock pointerdown (click /
     right-click / drag start), scroll-cycle, external drag-enter; menu/edit
     gates block opening. Tooltip suppressed while open. An `$effect` ships
     complete replacement specs (JSON-compared) when task state changes; the
     row-layout owner explicitly refreshes the same deduplicated path when
     structural width changes shift an icon's resting center. The helper retargets
     its left layer-shell margin over the row's matching 220ms easing curve; initial
     placement and width-driven recentering remain direct. The popup dismisses when
     its group vanishes/empties.
   - Session identity still reuses `menu-session.js` unchanged
     (`createMenuTokenSource`, `isCurrentMenuResult`,
     `resolveCurrentMenuGroup`, `resolveOriginalWindows`). Pure thumbnail
     eligibility, spec-key, window projection, and pick-resolution logic lives
     in `thumbnail-session.js` with focused tests; picks re-resolve the live
     group and intersect uuids exactly like menu dispatch.
   - Rust: `Thumbs`/`UpdateThumbs`/`CloseThumbs` bridge commands;
     `show_thumbs` mirrors the menu lifecycle (kill-and-respawn + generation)
     but keeps the child's stdin open for updates and streams validated NDJSON
     stdout lines to `window.__dock.thumbEvent`; helper EOF forwards an `exit`
     event; `Ready` (frontend reload) reaps any open popup so it can't orphan.
   - Dispatch: existing `activate`/`close` verbs; `close` gated on
     `closeable !== false` (menu parity).
   - First live acceptance round (2026-07-11) passed corridor, picks, zoom
     anchoring, reload safety, hard dismissals. Fixes from it:
     - **Retarget bug:** the grace expiry called the full `dismissThumbs`,
       which also cleared the dwell timer the *next* group had just armed —
       hover-retargeting could never complete. Split `closeThumbPopup`
       (popup only; grace / group-gone) from `dismissThumbs` (popup + dwell;
       hard dismissals).
     - **Pointer ejection on end-tile close:** closing the popup's last/first
       tile shrank + re-centred the surface out from under the pointer →
       hover-exit → grace dismissal. popup.qml now ratchets its width while
       hovered (grows immediately, never shrinks until the pointer leaves;
       row centred in the held width). Round 2: the release/growth animates
       (180ms OutCubic) instead of snapping, and the "✕ always closes the
       popup" report turned out to be the stacked-TapHandler double-fire
       (see D3), not geometry. Round 3, settled by eye: animating the window
       itself resizes the layer surface per frame — compositor-paced, below
       120fps — but a transparent-ENVELOPE variant (GPU-smooth inner panel,
       two surface resizes per cycle) was tried and REJECTED: the compositor
       blur rectangle lagged the animated panel, which reads worse than the
       slower-but-coherent whole-surface animation. Whole-surface animation
       stays (dead end recorded in popup.qml's header too). Tile hover/click
       handlers moved up to the whole tile column, so the title text
       activates too.
     - **Menu-dismiss re-arm:** `closeMenu` resets the hover key so the dwell
       re-arms without crossing a tile boundary.
     - **Click redesign (user redesign #1)** and the single-window toggle —
       see D1.
   - Pointerdown handling after the click redesign: any dock press kills the
     popup EXCEPT a press on the open popup's own icon column
     (`iconColumnAt`), which survives so the click can toggle it; drag start
     (`startDrag`) and right-click (`openMenu`) on that icon still dismiss
     explicitly.
4. **Live updates + polish.** ✅ FOLDED INTO SLICE 3 (2026-07-11): spec
   updates on task reconcile, empty-group auto-close, and retargeting all
   landed there; blur worked by default on this setup (helper class not in
   the better-blur-dx excludes — keep it IN Round-Corners Exclusions since
   the panel draws its own radius). Left as knobs, tune on demand: the
   screen/2 row cap + 240×150 base tile size (popup.qml constants),
   dwell/grace timings (App.svelte constants).

Slices 1→2→3 were strictly ordered; each shipped as one commit with this
file updated, menu-doc style.

## Skip list (deliberate, with reasons)

- **GStreamer/GTK consumption path** — dead on arrival: KWin's nodes are
  unregistered (`object.register=false`) and WirePlumber refuses the link
  ("target not found", probed). KPipeWire-only is not a preference, it's
  the only path.
- **xdg-desktop-portal screencast** — the permission dialog per session is
  exactly the UX this design's whitelist mechanism exists to avoid.
- **Persistent helper with stream prefetch** — recorded upgrade path in D2,
  not v1.
- **Scroll-to-cycle inside the popup** — icon scroll already owns cycling.
- **Single-window tile popups** — no ambiguity to resolve there (D1).
- **Scrolling strip for huge groups** — v1 shrinks tiles under a width cap.
- **Thumbnails inside the context menu** — superseded by this feature
  (original ZPR-14 scope decision).
- **Keyboard navigation in the popup** — it's a non-focusable hover surface
  by design; keyboard users have the menu's window list.

## Field notes / probe recipes (2026-07-11)

- Probe source lived in the session scratchpad (`sc-probe`, ~250 lines:
  wayland-client + wayland-protocols-plasma, `screencast` feature-module).
  Recreate cheaply: bind registry, print the two globals, bind wm 13..=18 for
  the uuid list, `stream_window(uuid, pointer=1)`, poll the queue with sleeps
  (~100 ms latency), then consume with:
  `qml6 pwtest.qml -- <node>` where pwtest.qml is a `Window` holding a
  `PipeWireSourceItem { nodeId: … }` logging `state`/`streamSize`/`ready`.
- Whitelist test desktop file (removed after probing):
  `~/.local/share/applications/sc-probe.desktop` with
  `Exec=<canonical probe path>`,
  `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management,zkde_screencast_unstable_v1`,
  `NoDisplay=true`. Effect was immediate for new connections.
- Qt logging gotcha: `qml6` console output goes to journald when stderr is
  not a tty — set `QT_FORCE_STDERR_LOGGING=1` when scripting it.
- `gst-launch-1.0 pipewiresrc path=<node>` and `target-object=<serial>` both
  fail against KWin nodes with `stream error: target not found`
  (`gstpipewiresrc.c on_state_changed`); `pw-cli info <node>` *can* inspect
  the node (`media.name = kwin-screencast-<app_id>`, `Stream/Output/Video`,
  suspended until a consumer attaches).
- Observed stream sizes match full window pixel size (e.g. 2423×1607,
  2726×1563 on this 2.5K display) — thumbnails downscale client-side;
  consider `allowDmaBuf` default (on) and only revisit if GPU-path artifacts
  appear.

## Field notes — geometry/lifecycle hardening (2026-07-12)

Three live-reported artifacts fixed; test rig was the standalone helper driven
by a handcrafted spec (icons render as placeholders — streams fail without real
window uuids, which is fine for chrome/geometry work).

- **Bottom edge + outline clipped ~1–2px.** Cause is fractional display scaling
  (this laptop is 1.5×): an odd *logical* size or margin maps to a half physical
  pixel, and KWin drops the bottom/right physical row (taking the edge outline
  with it). The original fix snapped both axes to an even logical value, because
  even × 1.5 is always integer: `gridSnap()` on the surface size in popup.qml
  and `snapEven()` on the layer margins in main.cpp. The later shared-arrow
  alignment keeps that snap for x, but preserves the host's exact integer y so
  the thumbnail and GTK tooltip tips cannot differ by one pixel; the pointed
  path is inset from the surface bottom, so its outline remains inside the
  buffer. (Even is the pragmatic x snap for 1.5×; a
  general fix would snap to `round(v*dpr)/dpr`, but even covers 1.25× partially
  and 1.5×/2× fully.)
- **Ghost of the popup lingers a few ms after dismissal.** Cause: the host tore
  the helper down with `child.kill()` (SIGKILL) — the process died before it
  could unmap its wl surface, so KWin kept compositing the last buffer + blur
  until it noticed the dead client. Fix = graceful dismissal: `kill_thumbs_child`
  now closes the helper's stdin (EOF) with a 150ms SIGKILL fallback, and the
  helper's `gracefulQuit` hides the view + `wl_display_flush`es the unmap before
  exiting. NOTE: use `wl_display_flush` (write-only), NOT `wl_display_roundtrip`
  — a roundtrip DEADLOCKS against QtWayland's own event dispatcher (it waits for
  a sync callback the dispatcher consumes). The EOF path was previously untested
  because SIGKILL always fired first; it exits cleanly in ~sub-frame time.
  Beware when testing standalone: a backgrounded helper inherits the shell's
  fifo write fd, so it never sees EOF — feed via `cat spec | helper` instead.
- **Stuttery width/height change on add/remove.** Cause: the C++ margin was
  recomputed from the *animating* `width` every frame to keep the popup centred,
  so at bottom-left anchor the surface grew rightward then slid left each frame
  (resize + reposition in separate wl commits = wobble); the 220ms anchor
  animation you'd added was also dead code (`widthChanged → placeMargins(false)`
  called `marginAnimation.stop()` on frame 1). Fix (settled by eye, kept): anchor
  the margin to `targetW` — the *un-animated* final width, exposed from popup.qml
  — and re-place only when targetW actually changes (tile added/removed), so the
  left edge holds still for the whole resize (one commit/frame). Tradeoff: growth
  is edge-anchored, not perfectly symmetric about centre; accepted as "a good
  sweetspot" live.
- **DEAD END — fixed-surface + client blur region.** Considered making the layer
  surface a fixed max size and animating the inner panel on the GPU (no surface
  resize), driving the blur to follow the panel via a client region. IMPOSSIBLE
  on this blur stack: the popup is force-blurred by **better-blur-dx**, whose
  `updateForceBlurRegion` (src/window.cpp) always sets the blur region to the
  whole `frameGeometry()` and ignores client-provided regions. A fixed surface
  would therefore blur as a fixed full-surface rounded rect — the blur can only
  track the panel if surface == panel (i.e. resize the surface, the current
  approach). The lone escape — exclude the popup from force-blur and use stock
  KWin blur (which *does* honour a client region) — would make the popup's blur
  read differently from the rest of the dock (plain gaussian vs better-blur-dx
  refraction + noise), so not worth it. **Whole-surface resize animation (the
  current constant-margin form) is the practical ceiling for this blur stack.**
  Only remaining lever is compositor-side: `RefractionMode=1` recomputes liquid-
  glass refraction every resize frame; a per-class `WindowOverride` toning it
  down for `surfboard-thumbnailer` could cheapen the resize (untried, kwinrc
  experiment, not app code).

## Appearance (2026-11-06)

The popup drew its own Dual look (QML Shapes, fill black 0.5, a dark and a
white line) whatever style the dock used, so with the plate and tooltip on
Glass it was the one surface without it. It now has its own appearance
settings, on the Grid panel's pattern (docs/stacks-settings.md).

**Settings → Window previews → Popup appearance:**

- **Corner radius** (default 10 px, today's; 1–32): always the popup's own.
  The plate's radius (32 here) looks odd on a popup this size (user), so
  matching never borrows it. 32 is the painter's ceiling
  (`tooltippaint.cpp` `Shape::normalized`), so paint and blur agree.
- **Match dock plate** (on by default): fill, opacity, outline style, Dual
  colours or Glass rows and squircle character come from Settings → Dock
  plate. Turning it off starts the popup's own copy from the plate's current
  values, so nothing changes until it is edited (as the Grid); turning it back
  on drops the copy. Its rows are the plate's (`PlateRows.qml`) without Blur
  radius or Corner radius.
- The group's reset restores both from the active preset
  (`resetpreviewsettings` with `target: "appearance"`; without a target the
  message still restores the whole page).

Config: `window_previews.glass` (absent or null = matching, else a full
`surfaces.plate`-shaped object whose radius fields are unused) and
`window_previews.corner_radius`. Configs and presets from before load as
matching at 10 px.

**Painter.** `popup.qml` paints with the stacks' `TooltipSurface` (the dock
tooltip's cairo painter and arrow equations), set up exactly as the Grid's
`PlatePanel`: plate rules, glass light carried into the pointer, the tooltip's
arrow and inset. The two sources (`stacks/native/tooltippaint.*`,
`tooltipsurface.*`) are compiled into the helper (thumbnailer/CMakeLists.txt,
cairo via pkg-config) instead of loading the KIO-linked stacks module into a
helper spawned per hover; `build.rs` watches them. `arrowDrawnCx`, the blur
metadata's pointer centre, uses the painter's clamp with the same radius and
inset. Plate rules mean Dual too takes the squircle K (the old Shapes path
drew circles), as the Grid does. Since package release 132 it also takes the
Grid's bell light (`bellRim`: light swelling to mid-edge, a side rim, a
dithered glow; docs/stacks-grid-revamp.md, "Bell rim"). It first added about
0.5 ms to a full repaint at 420 × 260 (1.9 to 2.4 ms). From release 133 it is
slightly cheaper than the old light (1.8 ms).

**Paint delivery.** The host resolves the paint (src/main.rs `popup_surface`:
own glass or the plate's, in the plate's keys, plus `radius` and the tooltip's
`inset`) into every open/replacement spec (`thumbs_spec`; pointed menus share
only the geometry). `PopupStyle` sends `{op:"style",surface}` to an open popup
whenever the paint changes: a Window previews edit, a plate edit while
matching, a preset load. It compares against the last paint, so unrelated
sliders send nothing.

**Blur.** `plate_blur.rs` publishes `surfboard-thumbnailer` as
`alpha-threshold` at the popup's fill when the effect reports
`alpha-threshold-rim` and its alpha mask is on: the blur is the popup's own
painted pixels at any radius and corner shape, the rule the Grid panel uses
with the same painter. Otherwise it publishes `pointed` with the popup's
radius, the superellipse exponent matched to its K, and the inset (the arrow
stays mined from the popup's two-rect region); an effect without published
shapes keeps the kwinrc `pointed` row, whose radius now follows the setting
(rewritten only when the radius changes). Published shapes are re-sent on the
effect's `surfaceShapesReset`.

**Evidence (headless rig, `~/dev/surfboard-grid-rig/thumbglass/`, run
`iconglass/runs/thumbs1`).** The real helper fed the user's plate glass as the
host sends it, one shot per published shape, then live restyles over stdin:
Glass, the alpha path, the pointed fallback and the kwinrc row all draw the
popup with the frost inside its outline at the corners and pointer (8×
zooms); radius 16 and a Dual restyle repaint the open popup in place. The
helper logs nothing but the expected stream failures for the rig's fake
window ids. Full repaint cost (`paintbench`, the painter alone, median of 60,
at 1.5): Glass 1.1 / 2.0 / 3.3 ms for 1 / 2 / 4 windows, Dual 0.3 / 0.5 /
1.0 ms; it runs at open and on each frame of a width animation (a window
added or removed while open), where the old Shapes path cost no CPU. Pointer
moves repaint only the pointer's band.

**Limitations.** Corner exactness was judged by zoomed shots over a photo, not
the per-pixel coverage solve; the alpha path is the one measured exact on the
Grid panel (docs/squircle-surfaces.md). The pointed fallback's superellipse
approximates the cubic corner. User-verified live in release 112.

### Tiles (2026-11-06, release 113)

The user's nits after release 112, all in `popup.qml` unless noted:

- **Concentric corners.** A tile's corner is the popup's radius less how far
  the tile sits inside the popup's painted edge (`pad − inset`), at least
  4 px, the radius tiles had before: 19 px popup, 12 px padding → 8 px. Its
  shape is the popup's squircle, a superellipse whose exponent matches the
  popup's cubic K at the 45° point, the same match the pointed blur mask
  uses; at these radii the two differ by well under 0.1 device px. The
  capture is cut to that squircle at its own fitted rect
  (`shaders/squircle.frag`, a layer effect), the tile's background and ring
  are one more shader (`shaders/frame.frag`). Color uniforms reach a
  ShaderEffect premultiplied already.
- **Centring (measured).** KPipeWire fits and centres the stream in whole
  logical pixels (`calculatePaintedRect`: `boundingRect().toRect()`,
  `QSize::scaled`, `QRect::moveCenter`, checked in its 6.8 source), and the
  tiles themselves sat on half device pixels at 1.5 (333 px → 499.5). Now
  tile sizes, the row and every capture rect are snapped to the device grid,
  and the PipeWireSourceItem keeps the stream's own size (so it paints its
  whole bounds) under a scale onto the fitted rect. Rig, real streams, gaps
  from capture to tile edge in device px: single window 25 / 25 left-right
  and 1 / 2 top-bottom before, 22 / 22 and 0 / 0 after; two windows 22 / 22
  and 156 / 155 (an odd total) with 0 / 0 vertically, capture edges on whole
  pixels.
- **Hover / active outline.** A 2 px ring just outside the tile, concentric
  with it, instead of a border inside the box: the capture used to cover
  part of it, so it read grey over the capture and light elsewhere, and the
  capture's square corners showed past the rounded border.
- **Window buttons.** QuickLook style: close, minimize and maximize (restore
  while maximized), light discs with the glyph knocked out in dark, at the
  start of the title row while the tile is hovered; the title keeps their
  room on both sides so it never re-elides. A button the window does not
  allow (capability bits from the task stream, `buildThumbnailWindows`) is
  faded and inert; minimize is off while minimized. Picks `minimize:` and
  `maximize:` (thumbnailer/main.cpp) resolve in the dock
  (`thumbnail-session.mjs`) to `minimize` and a `windowstate` maximized
  toggle from the state the dock knows; the popup stays open. Middle click
  still closes, a click elsewhere on the tile still activates. Chosen over a
  pill of buttons on the capture: nothing covers the live image and no extra
  blur pass is needed.

Rig: `~/dev/surfboard-grid-rig/thumbglass/session-live.sh` (two fixture
windows or `SINGLE=1`, real streams; `CLICKS=`, `MAXIMIZED=1`) and
`measure.py`; runs `live-base1`, `live-new2`, `live-single-*`, `live-new3`
(each button sent exactly its pick), `live-restore`.

### Title row (2026-11-06, release 114)

The user's next nits, in `popup.qml` and two new shaders:

- **Vibrant buttons, glyphs cut out.** Each window button is one
  ShaderEffect (`shaders/button.frag`): a disc of the title's light with the
  glyph subtracted, so the glass shows through the glyph. The light is the
  title's vibrancy: MultiEffect's contrast 0.1 then brightness 0.88 on white
  leave premultiplied rgb at 1 + 0.5·0.1 + 0.88 = 1.93 times alpha (its own
  `.qen` node in QtQuickEffectMaker gives the order), more light than the
  coverage hides, so the glass behind is brightened rather than covered. Disc
  levels 0.3, 0.45 hovered, 0.12 when the window does not allow the button
  (any level above 1 / 1.93 = 0.52 would clip). Glyphs are signed distances
  in the old 16-unit box, the cross's strokes unioned (no double-up); this
  also retires the per-button Rectangle, Shape and its layer.
- **Unminimize.** A minimized window's minimize button becomes Unminimize: a
  zoom-style triangle lifted off the minimize bar. `minimize:` is now a
  toggle like `maximize:`: the dock sends `windowstate` minimized off for a
  window it knows is minimized (the context menu's Minimize toggle, which
  restores without activating), `minimize` otherwise.
- **Zoom glyphs.** From the user's macOS reference shots (23 px discs):
  maximize's corner triangles keep their corners 0.225 of the diameter out
  from the centre but their hypotenuses come in to 0.107 of it (were 0.15),
  a 2.4 px gap on the 16 px disc (was 3.4); restore's triangles meet at the
  centre with legs 0.28 of the diameter.
- **Buttons over the title.** The title takes the row's full width (14 px
  padding each side) instead of reserving the buttons' room on both. The
  buttons overlay its start, and the title's own layer effect
  (`shaders/title.frag`, in place of MultiEffect: the same two colour steps,
  rig-identical by eye at 4x, total light within 0.02 %) erases a pill 4 px
  proud of the buttons, feathered over 8 px, faded with them. One pass on
  the layer the title already had; no extra texture.
- **Title on top (trial).** `titleOnTop` puts the title row above the
  capture; the tile is an Item with both rows placed on the device grid, so
  `false` restores the old layout exactly (rig: frame region max 2 levels
  from release 113).

Rig runs `nits-base1` (release 113), `nits-bottom1` (titleOnTop false),
`nits-top1`–`nits-top5`: long titles (`TITLE=`), `MINIMIZED=1 MAXIMIZED=1`
glyphs, a hovered button (`BUTTON_HOVER=`), and clicks on all three buttons
of a minimized, maximized window, each sending exactly its pick.

### Spacing (2026-11-07, release 115)

- **Padding, measured.** Rig, two windows at the user's 333 x 210 tiles,
  padding 12, at 1.5, device px from the painted edge (the surface edge plus
  the 1 px inset): left 16.5 and bottom 16.5 to the tile, right 17.5. The
  right's extra pixel is rounding: the tiles snap down to 499 device px
  each, and a surface of even logical width leaves an odd 37 px beside the
  row, so one side takes the spare pixel; a single tile leaves an even 38.
  Left as is: evening it out would only move the pixel into a tile or a
  gap.
- **Buttons at the padding.** The title row is now the buttons' height
  (16), its text box (20) centred on it, and the gap to the capture 12
  (was 20 and 8, the frame stays put). The buttons sat 2 px low; now the
  close disc is as far inside the top edge as the tiles are inside the
  sides, 16.5 device px from both painted edges in the rig. With the user's
  radius 19 and padding 12 the disc (radius 8, the tiles' concentric
  radius) is concentric with the popup's corner: rig centre (939, 1245),
  the corner's exactly.
- **Erase pill.** 7 px proud of the buttons (was 4), about one more letter,
  still feathered over 8 px.
- **Maximize.** Its triangles read a touch heavier than the cross: the
  corners come in 0.1 unit (0.219 of the diameter, was 0.225) with the
  hypotenuses and so the 2.4 px gap kept, 7 % less cut-out.

Rig run `nits2-a` (with `nits-top2` before); `thumbglass/profile.py` reads
luma along a row or column of a shot.

### Order and Unminimize (2026-11-07, release 116)

- **Order.** Close, maximize (restore), minimize (unminimize): QuickLook's,
  the zoom button second.
- **Unminimize.** A plain up chevron, as wide as the minimize bar and
  centred, in the cross's 1.6 unit round-capped stroke. A solid triangle
  over the bar read as eject, a chevron over the bar as home.
- **Erase pill.** 8 px proud of the buttons (was 7), feathered over 10 px
  (was 8).

Rig runs `nits3-a` (minimized, maximized: close, restore, unminimize; the
three clicks sent close:, maximize:, minimize: in that order), `nits3-b`
and `nits3-c` (the chevron alone).

### Many windows (2026-11-07, release 117)

Tiles shrink uniformly to keep the popup within `maxRowWidth` (half the
screen), now never narrower than the window buttons' pill (three 16 px
discs, two 6 px gaps and the 8 px erase reach at either end: 76 px), so
the buttons no longer overhang a small capture. Past that the popup
outgrows the cap, up to the screen less the host's 4 px margins
(`screenWidth`, a new context property); only a row too long even for the
screen takes tiles below the pill. The shrink also fits the tiles to the
space the gaps leave: it used to scale the tiles by cap / natural row
while the gaps kept their size, so a shrunk row overshot the cap by
(n − 1) · gap · (1 − shrink).

Rig (`thumbglass/session-many.sh`, `COUNT=` placeholder tiles, the user's
333 x 210 tiles, 16 px gap, 12 px padding), surface widths in logical px:
7 windows 960, the cap exactly (1016 before); 13 windows 1204 with 76 px
tiles (the cap would have needed 57 px); 25 windows 1908, 60 px tiles,
6 px inside either screen edge.
