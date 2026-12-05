# Settings UI architecture plan

> History: this is the Svelte/WebKit Settings. The QML Settings
> (`stacks/ui/settings/`, [qml-dock-port.md](qml-dock-port.md), slice 7)
> replaced it, and package release 101 deleted it; read file references
> here at commit `8b994a4`.

Status: accepted design; normal-window lifecycle, compositor-blurred visual
pass, interactive Appearance, reactive Layout, Behavior, Window Previews,
Files and Menus, and Advanced diagnostics are implemented.

## Implementation progress

Counter badges expose a **Show badges** switch and a **Badge label** choice in
Appearance: Count (the default), Asterisk (`*`), or None (fill and outline only).
Badges still appear only for icons with multiple windows and retain the existing
zoom and pixel-snap behavior. Hiding badges preserves their label and appearance;
text controls are hidden when there is no label. Both settings live under
`surfaces.counter_badge` (`enabled` and `label`) and use the normal live update,
auto-save, preset, and baseline-reset paths. Older configs and presets default to
enabled, numeric badges. Asterisk mode uses a centred SVG with its own pixel-size
setting (`asterisk_size`), capped to fit inside the badge. Its badge remains
circular regardless of symbol or digit text size; numeric counts can still widen
into a pill. Asterisk and digit sizes are saved independently.

The first vertical slice landed on 2026-07-14:

- the dock menu's `Settings...` action is live;
- one lazy, single-instance related WebView is created in the existing Rust host;
- a separate `settings.html` / `SettingsApp.svelte` entry renders the custom
  shell;
- the page receives a revisioned canonical Config snapshot from Rust;
- close destroys the Settings page, view, window buffers, and host session slot;
- Settings originally used a centered Overlay layer surface; the normal-window
  correction below supersedes that first implementation.

The second visual/surface pass landed on 2026-07-14:

- the Settings surface uses the dedicated `surfboard-settings-surface`
  per-toplevel application id for Better Blur's forced rounded SDF;
- its input region, `20px` CSS radius, and Better Blur rounded SDF use one
  allocation-derived geometry contract;
- Better Blur owns the final derivative-antialiased fractional edge while the
  WebView owns the glass tint and inner outlines;
- the clipped exterior CSS shadow/margin was removed, eliminating the faint
  rectangular allocation visible around the original shell;
- closing Settings tears down the related WebView, native window, and blur
  protocol objects;
- the shell was redesigned around an integrated warm-glass sidebar, SVG
  navigation, a large live surface stage, and a compact surface inspector.

The first interactive Appearance pass landed on 2026-07-14:

- custom range/numeric controls now edit every plate and tooltip SDF parameter;
- animation-frame-coalesced sparse preview patches flow through the canonical
  Rust store to the dock frontend, Cairo helpers, and Better Blur;
- normalized canonical snapshots immediately echo clamps and dependent values
  back to the controls, preventing renderer/UI drift;
- pointer release, keyboard commit, or a short idle interval atomically saves
  `config.json` and synchronizes Better Blur's durable KConfig values;
- closing Settings flushes an unfinished preview, and each surface group has a
  one-click reset to canonical defaults;
- Better Blur exposes an in-memory D-Bus preview method at
  `/org/kde/KWin/Effects/BetterBlurDX`, so continuous input repaints the final
  SDF mask without writing KConfig or reconfiguring the effect per frame.

Installing the Better Blur build that first introduces this object requires one
normal KWin process restart because KWin retains an already-loaded effect shared
library even after toggling the effect. Once that version is loaded, settings
previews and commits themselves require no dock or compositor restart.

The reactive Layout pass landed on 2026-07-14:

- nine semantic inputs now live in normalized, persisted Rust state: resting
  icon size, maximum zoom, tile gap, side/top/bottom padding, indicator offset,
  floating margin, and reserved top clearance;
- the dock frontend derives plate dimensions, hover envelope, input region,
  exclusive zone, tooltip/menu/thumbnail shelves, drag homes, row centers, and
  minimize targets from that single snapshot;
- the native plate's former independent `8px` margin was replaced by runtime
  layout IPC carried with the derived window/strut update;
- the invisible minimize anchor was enlarged to cover every normalized layout
  combination while preserving identical absolute screen targets;
- Layout uses the same typed preview/commit/reset protocol, animation-frame
  coalescing, canonical echoes, atomic auto-save, and close-time flush as
  Appearance;
- the Settings shell now enables Appearance and Layout navigation and includes
  a proportional contract preview for spacing, zoom, margin, and work-area
  clearance.

The Behavior and normal-window pass landed on 2026-07-14:

- Settings is now one frameless xdg-toplevel instead of two layer-shell Overlay
  surfaces, so KWin gives it ordinary stacking, minimize, activation, and move
  semantics;
- the traffic-light minimize/close controls are real, and capture-phase GTK
  handling turns non-interactive WebView header areas into a native compositor
  drag handle using the original pointer serial;
- the rounded input mask is attached directly to the related WebView's GDK
  surface, and a per-toplevel Wayland application id retains the dedicated
  Better Blur force/SDF rule without applying blur to the dock icon window;
- the former Settings backing helper process and binary were removed;
- floating/docked style, launch animation, hover-intent delay, thumbnail dwell,
  and popup corridor grace now live in normalized Rust state and update the
  dock frontend immediately;
- Behavior uses typed preview/commit/reset, animation-frame coalescing,
  canonical echoes, atomic auto-save, and close-time flushing.

The Window Previews pass landed on 2026-07-14:

- Settings reapplies its dedicated per-toplevel application id after GTK's
  first map (which otherwise restores the parent application id), and that id
  is explicitly admitted through the dock's internal-surface filter; its normal
  xdg-toplevel therefore has a themed running-app tile and can be restored from
  the dock after minimizing while render-only helpers remain hidden;
- the Settings task cannot be pinned or launched as a second process, while its
  normal minimize, restore, move, and close controls remain available;
- single-window popup eligibility and normalized thumbnail width, height, tile
  gap, and panel padding are now available in the custom Preview studio;
- geometry changes travel through the dock's open-popup spec into QML context
  properties, resizing an already-visible PipeWire thumbnail surface in place;
- the preview geometry contract uses the same typed preview/commit/reset,
  canonical echo, atomic save, and close-time flush lifecycle as other pages.

The Files and Menus pass landed on 2026-07-14:

- the existing Recent Files global gate, bounded 1–10 result count, and sparse
  per-application inherit/show/hide map now have a complete custom UI;
- Settings receives a one-shot name/icon catalog for pinned and currently
  running applications, avoiding repeated base64 icon payloads in revisioned
  snapshots while still allowing arbitrary desktop app ids to be added;
- optional MPRIS media controls and Places/Devices contributors now have
  normalized persisted visibility settings consumed at native-menu composition
  time; disabled providers disappear without changing core window actions;
- the live stage mirrors the next menu's provider composition and the typed
  preview/commit/reset lifecycle updates the dock immediately without restart;
- application overrides commit atomically per row and continue to take
  precedence over the global Recent Files switch.

The Advanced pass landed on 2026-07-14:

- the native host now reports the live Better Blur D-Bus preview path and the
  durable KConfig/reconfigure path independently, using actual worker results
  rather than inferring compositor health from the settings connection;
- Wayland availability, the Settings surface's direct fractional mask,
  thumbnail renderer installation, and related-WebView architecture are
  exposed as concrete runtime capabilities;
- the normalized plate, pointed-tooltip, and Settings surface contracts include
  exact cubic/SDF values and derived plate blur compensation for fidelity
  checks;
- an explicit re-synchronize action revalidates both live and durable Better
  Blur paths without restarting the dock or KWin;
- safe operational tools reload only the dock page, open the dock Web Inspector
  (including its `__magProfile()` helper), and copy a timestamped diagnostic snapshot of runtime and
  canonical configuration state.

The adaptive shell pass landed on 2026-07-14:

- Settings is a normally resizable xdg-toplevel with a 720x520 minimum rather
  than a fixed 900x650 allocation;
- GDK surface width/height notifications arrive inside GTK's configure cycle;
  the canonical finite blur/input spans are replaced synchronously there so
  both become pending state before WebKit submits the matching resized buffer;
- Better Blur's SDF remains authoritative for the fractional visual edge, while
  the client region supplies activation and protocol-compatible coarse bounds;
- edge and corner presses enter the compositor's native resize loop using the
  original pointer serial, while CSS-only handle layers provide the expected
  resize cursors without implementing window movement in JavaScript;
- normal window dimensions are stored in canonical config after a 300ms quiet
  period, while maximized/fullscreen allocations are ignored and restored sizes
  are constrained to the active monitor;
- the Svelte shell switches from the full sidebar and split studio to compact
  icon navigation and vertically scrollable studios at narrow widths;
- Advanced diagnostics reads the live WebView allocation, so its Settings
  surface geometry remains accurate throughout a resize.

The default window remains 900x650, but size is now live, persisted, and bounded
by a 720x520 minimum plus the active monitor's available geometry.

The original Overlay role was rejected after live use because it stayed above
ordinary windows and could neither move nor minimize. A regular xdg-toplevel is
the correct semantic role for a preferences window. Its dedicated app id is a
visible exception to the dock's helper-surface filter, so the dock itself is a
stable minimize/restore target without exposing render-only surfaces.

Initial profiling confirmed that dock plus Settings retained one WebKit web
process and one network process. WebKit's related-view contract is therefore
working on the installed build. The production bundle also emits the settings
entry separately while sharing the Svelte/vendor chunk. Teardown and recreation
remain acceptance tests as interactive pages are added.

This document is the durable plan for surfboard's Settings UI. The primary
requirements are a fully custom and fluid interface, real compositor blur,
live reactive updates without restarting the dock or KWin, strict rendering
fidelity, and bounded resource cost while Settings is open.

## Architectural decision

**Superseded 2026-11-01 (QML dock port, slice 6):** Settings now runs in its own
process, `surfboard --settings-surface`, started when Settings opens and gone
when it closes (`src/settings_window.rs`). That process owns the window, its
WebView and the window chrome; the dock host keeps every setting's logic and
talks to it over JSON lines (`src/settings_view.rs`), with the same
`window.__settings.<entry>` calls and page messages as before. The related view
below no longer exists: the QML dock has no page to relate to, and an in-host
Settings view left its WebKit web and network processes running after close
(measured in [qml-dock-port.md](qml-dock-port.md), slice 6 log). Settings moves
to QML in slice 7; the text below is the original design.

Settings will be a separate frameless window with a Svelte UI inside WebKitGTK,
but it will be owned by the existing `surfboard` Rust process. It will not be
a second always-running helper with an independent WebKit process stack, and it
will not use native GTK controls for the visible UI.

The settings `WebView` will be created lazily as a **related view** of the dock
`WebView`, using the same origin, `WebKitWebContext`, network session, cache,
GPU/network infrastructure, frontend toolchain, design tokens, and shared code
chunks. The settings page will be a separate Vite entry such as
`settings.html` / `SettingsApp.svelte`.

A second `WebView` cannot be literally free: while the window is open it has
its own page, DOM, Svelte state, compositing layers, and window buffers. The
design avoids a second independent browser stack and makes all incremental
resources temporary. Closing Settings destroys the view and releases that
state. No settings WebView or renderer is kept resident while the UI is closed.

The settings glass is requested directly on the content toplevel. The main
`surfboard` class remains excluded from forced blur because it also owns the
transparent dock icon WebView; GDK's Wayland per-toplevel application-id API
assigns only Settings to `surfboard-settings-surface`, retaining the dedicated
Better Blur rounded override without another native window or process.

```text
One surfboard Rust host process
  |
  +-- Dock WebView (always present)
  |
  +-- Settings WebView (related view; exists only while open)
  |     `-- SettingsApp.svelte
  |
  +-- Authoritative settings store
  |     +-- config.json
  |     +-- dock frontend runtime
  |     +-- native plate and tooltip
  |     +-- thumbnail surfaces
  |     `-- Better Blur runtime + KConfig
  `-- direct Settings input mask + Better Blur class/SDF (open only with Settings)
```

This arrangement keeps state transport direct, reuses WebKit resources, and
avoids permanently coupling a large settings DOM to the dock's hot render tree.
It does mean the two related pages may contend for the same WebKit web process
while Settings is open. That tradeoff must be profiled against the alternative
of an isolated renderer; isolation will be considered only if measured dock
jank justifies its extra memory.

## Window and rendering model

The Settings window will provide:

- a transparent, frameless Wayland surface;
- a real compositor-blurred rounded or squircle glass shell;
- custom Svelte buttons, toggles, sliders, numeric fields, navigation, cards,
  dialogs, and toasts;
- proper keyboard focus, text input, scrolling, focus rings, and shortcuts;
- custom close/minimize behavior and native compositor dragging from the header;
- reduced-motion support and responsive layout;
- single-instance behavior: opening Settings again raises the existing window;
- automatic teardown when either the window or dock exits.

The main glass comes from Better Blur rather than CSS `backdrop-filter`, because
only the compositor can sample the desktop behind the Wayland surface. Internal
cards use translucency and local CSS effects; they do not each become native
surfaces. The blur mask must use the same fractional SDF approach as the plate
and tooltip.

The dock remains visible while Settings is open so every change can be judged
against the real surface immediately.

### Window chrome notes (2026-12-03)

- **Shape:** the window is the dock plate's squircle at radius 22
  (`settings_surface::RADIUS`, `Style.windowRadius`): `lib/squircle.mjs` gives
  the fill, the sidebar and pane halves, the outline rings (`SquircleShape`)
  and the input mask (straight bands plus each corner's scanned rows,
  mirrored), at the plate's k. Better Blur RX masks the blur with the plate's
  superellipse through the `surfboard-settings-surface` override row
  (`squircle`, no inset). A plate k change reshapes Settings with it.
- **Cursors:** a MouseArea carries a cursor (the arrow) even disabled, so a
  full-window one on top hid the resize edges' cursors, the header's open hand
  and the picker's crosshair; presses still resized. FocusKeeper's press
  catcher is a PointHandler and OverlayLayer's exists only while an overlay is
  open. Rig: iconglass step `settingsresize` (WAYLAND_DEBUG shows the shapes);
  `surfboard-grid-rig/cursorprobe` is the minimal repro.
- **Traffic lights:** with the plate's Glass outline style they are the
  KustomSierraBreeze glass, as Ghostty's and Obsidian's (`GlassLight`,
  `lib/glass-lights.mjs`): `scripts/glassgen.py`'s baked layers ported to
  gradient-filled vector circles drawn at the window's scale. Rastered SVGs
  (the first try) resampled at 1.5 into pointy, over-sharp circles, and
  cross-faded pictures flickered; here hover and press are amounts eased over
  150 ms through the same layers (test: the port equals the generator's SVGs
  in `stacks/fixtures/glass` at every look). An inactive window shows the
  muted white glass and white glyphs at 0.6 (Ghostty's), drawn as one layer
  so the close glyph's crossing strokes do not add up; focus changes fade the
  two looks over 150 ms. While maximized the zoom glyph turns inward
  (Obsidian's restore glyph, at 14.5 px against the outward glyph's 13). The
  vertical zoom keeps the outward glyph: Settings does not learn of it.
  The inactive glyphs draw straight at 0.6, except close, whose strokes
  cross: it fades as one layer, on a box at the drawn size. Earlier the layer
  sat on the scaled path, rendered at the path's own box and scaled to the
  glyph, so minimize's 10 px box drawn at 15 came out soft at 1.5 (fixed
  2026-12-05, release 163; user-verified live).

## Source of truth and reactive state flow

The Rust host remains the only authoritative owner of persisted settings. The
Settings UI must never edit `config.json` or Better Blur configuration directly.

```text
Settings control input
        |
        v
small typed preview/commit patch
        |
        v
Rust settings store: validate + normalize + revise
        |
        +-- canonical state back to Settings
        +-- dock Svelte runtime
        +-- native surface IPC
        +-- Better Blur runtime preview
        `-- debounced persistence
```

The state protocol will use:

- a versioned settings schema with migrations;
- a monotonically increasing revision number;
- complete canonical snapshots on open/reload;
- small typed patches during interaction;
- host-side normalization even when the UI already constrains a value;
- canonical echoes so clamped values cannot leave UI and renderer out of sync;
- capability data for optional integrations such as Better Blur.

The existing `window.__dock.updateSurfaceSettings()` API remains compatible and
enters the same canonical mutation path as the Settings page. Layout has the
matching `getLayoutSettings()` / `updateLayoutSettings()` development API, and
Behavior has `getBehaviorSettings()` / `updateBehaviorSettings()`.

## Preview, commit, and persistence

There will be no Apply button. Settings preview immediately and auto-save.

- Continuous slider input is coalesced to at most one runtime patch per animation
  frame.
- Native surfaces and dock frontend geometry update immediately.
- The canonical normalized value is echoed to the Settings UI.
- Disk persistence is debounced until pointer release or a short idle period.
- Config writes become atomic (temporary file plus rename).
- Closing the window flushes any pending commit.
- Each control and section supports reset; recent changes support an undo toast.

Better Blur's KConfig/reconfigure worker remains the durable commit path, while
continuous SDF input uses its lightweight in-memory Qt D-Bus interface. The
dock keeps a session-bus connection on a background worker and coalesces queued
snapshots, avoiding helper processes, main-thread waits, KConfig writes, and
effect reconfiguration per frame. The final idle/release value is still
persisted to Better Blur KConfig, preserving automatic startup synchronization.

If Better Blur is unavailable, native/client rendering continues to update and
the UI reports compositor preview as unavailable instead of failing the setting.

## Initial information architecture

### Appearance

- plate corner radius;
- squircle character;
- advanced blur-radius compensation;
- independent tooltip Dual / Glass style, tint, opacity, and outline controls;
- tooltip radius and Glass squircle character;
- arrow height and half-width;
- shoulder and tip rounding;
- tooltip blur inset;
- derivative-AA feather;

### Layout

- resting icon size and maximum zoom;
- tile gap and side padding;
- top and bottom padding;
- indicator offset;
- floating margin;
- reserved top clearance.

Only semantic inputs are persisted. Plate dimensions, input regions, exclusive
zone, tooltip anchors, minimize targets, drag homes, and popup anchors remain
derived from the reactive geometry contract.

### Behavior

- floating/docked style;
- launch animation variant;
- hover-intent delay;
- thumbnail dwell and popup corridor grace;
- later: fixed, dodge-windows, and auto-hide modes.

### Window previews

- single-window preview toggle;
- thumbnail dimensions and spacing;
- popup timing (owned by Behavior and linked from this page);
- popup appearance (2026-11-06): its own corner radius, and Match dock plate
  or its own glass rows ([thumbnail popup](thumbnail-popup.md#appearance-2026-11-06)).

### Files and menus

- Recent Files global gate and result limit;
- per-application Recent Files overrides;
- MPRIS media and Places/Devices menu visibility.

### Advanced

- Better Blur capability and synchronization status;
- exact SDF values and blur compensation;
- reset/re-synchronize compositor settings;
- diagnostics useful for development and fidelity checks.

Better Blur's own KCM may expose the new SDF fields under an advanced custom
surface section for standalone/manual use. It must clearly indicate that
surfboard-managed values are overwritten by dock synchronization. Ordinary
users tune the dock through this Settings UI.

## Resource and performance rules

The Settings implementation must satisfy these rules:

- no settings WebView exists while Settings is closed;
- no duplicate frontend dependency bundle is shipped solely for Settings;
- shared components and vendor modules are emitted as common Vite chunks;
- both pages use the same origin, related view, WebKit context, and network
  session;
- the Settings page does not subscribe to task/window streams it does not need;
- only changed settings fields cross the hot bridge;
- no synchronous shell commands, KConfig writes, or D-Bus waits run on GTK's
  main thread;
- expensive lists render lazily, and hidden settings pages stop animating;
- animations prefer transform and opacity and respect reduced motion;
- closing Settings destroys its DOM, WebView, native window buffers, and native
  input-mask state;
- resource sharing claims must be confirmed by profiling rather than assumed.

Before calling the shell complete, capture idle and animated measurements for:

- dock-only RSS, WebKit processes, GPU process, and frame cadence;
- dock plus an idle Settings window;
- dock plus an actively animated/dragged settings slider;
- memory and process state after closing Settings;
- display scales 1.0, 1.25, 1.5, and 2.0;
- Better Blur present and absent.

Acceptance requires no persistent post-close WebView overhead and no material
dock frame regression while interacting with Settings. If a related view still
creates unexpected extra WebKit processes on the installed WebKitGTK version,
that behavior must be measured and the design revisited before adding more UI.

## Delivery sequence

1. Refactor settings mutations behind a typed, revisioned Rust store.
2. Add schema versioning, migrations, atomic writes, and debounced commits.
3. Add the lazy related Settings WebView and second Vite entry.
4. Establish window lifecycle, focus, single-instance behavior, and teardown.
5. Implement the compositor-blurred settings shell and fractional mask.
6. Build shared design tokens and core custom controls.
7. Connect the disabled `Settings...` dock-menu item.
8. Add Better Blur's direct in-memory preview interface.
9. Ship the Surface Appearance section using the existing runtime contract.
10. Make the full dock geometry contract reactive and ship Layout controls.
11. Add Behavior, then Window Previews, Files, and Advanced sections.
12. Add Better Blur's advanced KCM controls for manual/standalone tuning.

Each slice must remain usable and testable on its own. New controls are not
added until all of their consumers can update live or the UI explicitly labels
the setting as restart-required. The intended normal case is always zero
restart.

## Non-negotiable outcomes

- The UI is custom, fluid, and visually consistent with the dock.
- The dock remains responsive while Settings is open.
- Ordinary settings never require restarting the dock or KWin.
- Every renderer consumes the same normalized state revision.
- Better Blur remains synchronized without damaging unrelated window rules.
- Rendering fidelity takes precedence over hiding necessary advanced controls.
- Resource use is lazy, shared where WebKit permits, measured, and fully released
  when Settings closes.
