# Settings UI architecture plan

Status: accepted design; shell/lifecycle, compositor-blurred visual pass,
interactive Appearance, and reactive Layout slices are implemented.

## Implementation progress

The first vertical slice landed on 2026-07-14:

- the dock menu's `Settings...` action is live;
- one lazy, single-instance related WebView is created in the existing Rust host;
- a separate `settings.html` / `SettingsApp.svelte` entry renders the custom
  shell;
- the page receives a revisioned canonical Config snapshot from Rust;
- close destroys the Settings page, view, window buffers, and host session slot;
- Settings uses a centered Overlay layer surface with on-demand keyboard focus.

The second visual/surface pass landed on 2026-07-14:

- a lazy `svelte-dock-settings-surface` GTK helper now sits exactly behind the
  related WebView and has no input region;
- its circular Cairo path, integer Wayland fallback region, `20px` CSS radius,
  and Better Blur rounded SDF use one 900x650 geometry contract;
- Better Blur owns the final derivative-antialiased fractional edge while the
  helper owns the glass tint and native inner/outer outlines;
- content mapping waits for the backing surface's first committed frame, so two
  Overlay surfaces stack deterministically without a timing guess;
- the clipped exterior CSS shadow/margin was removed, eliminating the faint
  rectangular allocation visible around the original shell;
- closing Settings tears down both the related WebView and native backing helper;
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

The current pair is deliberately fixed at 900x650. Arbitrary resizing will be
enabled only after the host and helper share a typed resize protocol, because a
WebView/backing size disagreement would violate the exact blur contract.

The Overlay role is intentional. A regular Wayland toplevel opened after the
native menu helper returns has no activation token and can be placed behind the
active application. The centered layer surface presents deterministically
without focus-stealing workarounds; it remains non-exclusive and exists only
while explicitly open.

Initial profiling confirmed that dock plus Settings retained one WebKit web
process and one network process. WebKit's related-view contract is therefore
working on the installed build. The production bundle also emits the settings
entry separately while sharing the Svelte/vendor chunk. Teardown and recreation
remain acceptance tests as interactive pages are added.

This document is the durable plan for svelte-dock's Settings UI. The primary
requirements are a fully custom and fluid interface, real compositor blur,
live reactive updates without restarting the dock or KWin, strict rendering
fidelity, and bounded resource cost while Settings is open.

## Architectural decision

Settings will be a separate frameless window with a Svelte UI inside WebKitGTK,
but it will be owned by the existing `svelte-dock` Rust process. It will not be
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

The settings glass uses a small native backing-surface helper behind the content
window, following the existing plate/content split. The main `svelte-dock`
class must remain excluded from forced blur because it also owns the transparent
dock icon WebView. The `svelte-dock-settings-surface` class lets Better Blur
apply a dedicated rounded override without broadening blur to the dock content
surface. The helper contains Cairo/Wayland blur plumbing only, not another
WebView.

```text
One svelte-dock Rust host process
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
  |
  `-- lightweight settings blur backing surface (no WebView; open only with Settings)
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
- custom close/minimize behavior and a draggable header if the selected Wayland
  surface role permits it;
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
matching `getLayoutSettings()` / `updateLayoutSettings()` development API.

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
- tooltip radius;
- arrow height and half-width;
- shoulder and tip rounding;
- tooltip blur inset;
- derivative-AA feather;
- later: glass tint, opacity, border, and shadow.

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
- hover and timing behavior;
- later: fixed, dodge-windows, and auto-hide modes.

### Window previews

- single-window preview toggle;
- thumbnail dimensions and spacing;
- popup timing;
- future thumbnail surface appearance and SDF integration.

### Files and menus

- Recent Files global gate and result limit;
- per-application Recent Files overrides;
- context-menu preferences.

### Advanced

- Better Blur capability and synchronization status;
- exact SDF values and blur compensation;
- reset/re-synchronize compositor settings;
- diagnostics useful for development and fidelity checks.

Better Blur's own KCM may expose the new SDF fields under an advanced custom
surface section for standalone/manual use. It must clearly indicate that
svelte-dock-managed values are overwritten by dock synchronization. Ordinary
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
- closing Settings destroys its DOM, WebView, native window buffers, and any
  optional backing surface;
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
11. Add Behavior, Window Previews, Files, and Advanced sections.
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
