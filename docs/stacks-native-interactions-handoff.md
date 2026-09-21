# Stacks native interactions — handoff and review findings

## Follow-up disposition — 2026-09-21

The review below describes an earlier snapshot. Current implementation and
acceptance are recorded in [the stacks plan](stacks-plan.md#native-interactions-follow-up--2026-09-21).
Keep the unverified findings as hypotheses, not established regressions.

- Grid vertical drag stealing is fixed (`preventStealing`); the behavioral test
  verifies a drag without activation or viewport scrolling. The user verified
  real Fan/Grid drops into Dolphin and another app, with stack closure.
- Overflow is activation-only. Open paths share the KIO URL launcher. Native
  drags use bounded cached previews with a theme-icon fallback. The QApplication
  guard also covers final lifetime checks.
- Native tests now include Copy To/Move To submenu navigation and a Properties
  dialog surviving popup closure. Both native test executables and QML checks
  pass. Menu deletion remains deferred for nested dialog event loops.
- Bottom-edge menu Wayland configurations fit the output in both views. This
  establishes bounds, not visual acceptance of menu styling or shadows.
- Only `RespectSystemStyle` is supported by this Quickshell runtime;
  `UseSystemStyle` produced an unrecognized-pragma warning. The live test also
  requires `SURFBOARD_STACK_BACKEND="$PWD/stacks/folder.py"`, not just the folder.
- Grid hover still sets selection and uses the selected-or-hovered fill. The
  claim below that the fill was simply lost overstates the current behavior.
- The referenced bottom dock strip is the dock edge trigger. Overlay interception
  is an intentional consequence of dismiss-only input; dock hover/edge coordination
  and helper supervision remain integration work. Clipboard ownership can retain
  a hidden process; arbitrary plugin jobs without tracked delegates remain a limit.
- User found full-screen guard blur. The input-only guard now commits constant
  zero surface alpha to suppress compositor force-blur. Both initial mapping and
  menu-restoration traces pass; user visually verified the fix. A subsequent
  menu-blur-on-hover issue was traced to KDE's lazy effect binding deferring the
  blur request past the last opening commit. Early effect discovery now leaves
  that request followed by the style's repaint, with no pointer motion required
  in either view. See the plan for traces and pending visual acceptance.
- Five sequential launches per view exited successfully through terminal frames.
  Current protocol-initialization-to-first-mapped-commit medians were 268ms Fan
  and 285ms Grid with the three-text-file fixture. No controlled before/after
  comparison was made; these are not animation frame-time measurements.

## Original review snapshot

Recorded 2026-09-21. Continues the work-in-progress slice on native file
interactions for the bounded Fan/Grid stacks (see `docs/stacks-plan.md`,
"Usable interactions"). The previous session stopped on a usage limit, so the
working tree is uncommitted and partially validated. This document lists what is
in the tree, what was verified, and a reviewed list of findings to fix.

Read `AGENTS.md` and `docs/stacks-plan.md` first. Do not rebuild the discarded
provider/indexer architecture. Keep the accepted responsiveness.

## How to use this document

- Each finding carries a confidence label. **Verified** was reproduced or read
  directly from code/logs. **Likely** follows from known Qt/KDE behaviour but was
  not reproduced here. **Unverified** is a plausible concern that needs a check
  before any change.
- Before fixing anything, check whether it is already fixed. The review was of a
  snapshot; the tree may have moved. Skip an item if `git diff`, the code, or a
  quick test shows it resolved, and record that in the progress log instead.
- Do not fix by widening scope. If an item belongs to dock integration, note it
  under "Deferred to dock integration" in `docs/stacks-plan.md` and move on.

## State of the tree

Uncommitted changes on `master` after `7244b93`:

- `stacks/native/fileactions.{h,cpp}` — `FileActions` QML item: async `KIO::stat`
  then a `QMenu` built from `KFileItemActions` (Open, Open With, Cut/Copy/Paste,
  Rename, Trash/Delete, service actions, Copy To/Move To, Properties). Native
  `QDrag` with URI mime data. `finishPopup()` gates `finished` on
  `ActionLifetime::busy()`.
- `stacks/native/actionlifetime.{h,cpp}` — process-lifetime tracker: installs a
  `KIO::JobUiDelegateFactory` whose delegate tracks every job it is attached to,
  tracks explicitly registered objects (dialogs, jobs, the menu), keeps the
  process alive while it owns the clipboard after Cut/Copy, and treats any
  visible top-level widget as busy.
- `stacks/native/fileactions_test.cpp` — four offscreen tests (menu content and
  clipboard semantics, pending menu cannot appear after close, accepted copy
  outlives popup, drag source retained until return).
- `stacks/ui/FilePointer.qml` — shared MouseArea: captures URI at press, left
  click activates, right click requests menu, movement past `drag.threshold`
  requests a drag once.
- `stacks/ui/OutsideClickGuard.qml` — per-screen full-size transparent Overlay
  layer surface whose input region subtracts the stack window; first outside
  press dismisses. Hidden while a menu or drag is active.
- `stacks/ui/FocusDismissal.qml` — new `suspended` property; a focus loss during
  a native interaction is re-evaluated when the interaction ends.
- `stacks/ui/shell.qml` — `UseQApplication` + `RespectSystemStyle` pragmas,
  whole-window input mask (Fan gaps now dismiss), root press-to-close MouseArea,
  `FileActions` wiring, error label, `finishPopup()` replaces `Qt.quit()`.
- `stacks/ui/{FanView,GridView,StackItem}.qml` — route menu/drag signals
  through `FilePointer`; Grid cell pointer covers the whole cell.
- `stacks/ui/InteractionTest.qml` — adds suspension and pointer gesture cases.
- `stacks/ui/NativeMenuTest.qml` — live-Wayland probe: opens a menu over the
  production shell, Escape closes it, verifies the guard is restored, clicks the
  guard. Needs `SURFBOARD_STACK_FOLDER` pointing at a folder containing
  `one.txt` (a fixture exists at `build/stack-native-fixture/`).
- `stacks/native/CMakeLists.txt` — adds Qt6 Widgets, KF6 KIO (KIOWidgets,
  KIOFileWidgets) and the `fileactions` ctest.
- `stacks/launch.py` — drops `--no-duplicate` so a hidden instance that still
  owns a job or the clipboard does not block a new opening.

### What passed (evidence)

| Check | Result | Evidence |
|---|---|---|
| `ctest` in `build/stacks-native` (offscreen) | 2/2 pass | run 2026-09-21 |
| `InteractionTest.qml` (offscreen) | PASS | run 2026-09-21 |
| Native menu on live Wayland | pass | `build/stack-native-menu-test.log`: `xdg_popup.grab`, layer-surface `get_popup`, keyboard focus 42→56→42, guard restored, outside click dismissed |
| Fan/Grid launch + teardown traces | pass | `build/stack-native-{fan,grid}.log` |

### What has no evidence yet

- Native drag on live Wayland. No `wl_data_device.start_drag` or
  `wl_data_source` appears in any log under `build/`. The offscreen test returns
  immediately because `QOffscreenDrag` does not run a drag. Dropping into Dolphin
  and into a second application is an acceptance requirement and is unverified.
- Submenus (Open With, Copy To, Move To, service actions) were never exercised.
- Menu placement when the anchor sits near the screen bottom (lowest Fan item).
- Startup cost of `UseQApplication` plus KIO/Widgets libraries per opening.
- `docs/stacks-plan.md` progress section was not updated for this slice.

Run commands:

```sh
bash scripts/stacks-run.sh --folder ~/Downloads --view fan      # builds native module if stale
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software ctest --test-dir build/stacks-native --output-on-failure
QT_QPA_PLATFORM=offscreen QML_IMPORT_PATH=build/stacks-native \
  build/quickshell-local/src/quickshell --path stacks/ui/InteractionTest.qml
# Live menu probe (needs a Wayland session):
SURFBOARD_STACK_FOLDER=$PWD/build/stack-native-fixture SURFBOARD_STACK_VIEW=fan \
  QML_IMPORT_PATH=build/stacks-native build/quickshell-local/src/quickshell --path stacks/ui/NativeMenuTest.qml
```

## Findings to fix, in priority order

### 1. Grid drag-out is stolen by the Flickable — Likely

`stacks/ui/GridView.qml` wraps cells in a `Flickable`. Flickables filter child
mouse events and take the grab once vertical movement exceeds the start-drag
distance, which is the same threshold `FilePointer` uses. A vertical drag from a
cell therefore scrolls the grid instead of starting the file drag; only a
horizontal-first movement reaches `dragRequested`.

Fix: set `preventStealing: true` on `FilePointer` (or on the Grid instance only).
Wheel scrolling still works; mouse-flick scrolling is lost, which is acceptable
on a desktop popup. Verify on live Wayland by dragging a Grid cell straight up
into Dolphin.

### 2. Untracked work is killed by `finished` → `Qt.quit()` — Likely

`ActionLifetime::busy()` sees jobs that received a KIO UI delegate, explicitly
tracked objects, visible top-level widgets, and clipboard ownership. Actions from
`KFileItemActions::addActionsTo` include third-party `kfileitemaction` plugins
that may run `QProcess` or jobs without a delegate. Those die when the popup
finishes. Detached launches are unaffected.

Options, cheapest first: a short grace period after `actionAccepted` before
`checkFinished` can succeed; tracking `QProcess` children of `qApp`; documenting
the limitation. Pick one and record it in the plan.

### 3. The outside-click guard covers the dock — Verified

`OutsideClickGuard.qml` uses `WlrLayer.Overlay`; the dock window is
`Layer::Top` (`src/main.rs:719`). While a stack is open the dock never receives
pointer motion, so its zoom collapses, auto-hide modes hide it, and a click on
any dock icon is consumed by the guard (the user must click twice). The
thumbnail popup also lives on Overlay (`src/main.rs:7444`); check ordering.

This is dock-integration scope. For now: subtract the dock rectangle from the
guard mask when the host supplies it, and plan for the host to close the stack
over IPC when it handles a click. Record under dock integration in the plan;
do not start host changes in this slice.

### 4. Overflow pill offers destructive actions on the stack's own folder — Verified

`stacks/ui/FanView.qml` gives the "N more in Dolphin" pill and its label a full
`FilePointer`, so right-click offers Trash/Delete/Rename on the folder the stack
is showing, and a drag drags the folder. Grid's "Open in Dolphin" text
(`stacks/ui/GridView.qml`, bottom) is a plain MouseArea. Make the pill
activation-only (or a deliberately restricted menu) and keep both views
consistent.

### 5. Two different "open" paths — Verified

Menu "Open" uses `KIO::OpenUrlJob` (KDE mime handling, executable trust checks,
tracked lifetime). Left-click activation in `shell.qml` uses
`Quickshell.execDetached(["xdg-open", uri])`. Unify on `OpenUrlJob` through
`FileActions` so behaviour and lifetime match, and so later launch isolation
(`klauncher/`) applies to both.

### 6. Hidden processes linger after Cut/Copy — Verified, decision needed

After Cut/Copy the whole Quickshell + KIO + Widgets process stays alive until
another application takes the clipboard. Each opening is a separate process
(`--no-duplicate` was removed), so several can linger. Klipper's "prevent empty
clipboard" restores plain content when an owner exits, but the KDE cut marker
(`application/x-kde-cutselection`) is lost with the owner. Also, a stuck job on
a dead mount keeps an invisible process alive forever.

Acceptable for this standalone slice. Document the cost and the intended
long-term owner (the existing Qt/KIO companion in `klauncher/`, or a small
clipboard holder). Consider a watchdog for jobs with no progress.

### 7. Menu placement near the screen bottom — Unverified

The stack is a layer surface; Qt does not know its global position, so
`QMenu::popup` pre-clamps against the wrong coordinates and relies on the
xdg-positioner flip/slide adjustments. Right-click the lowest Fan item and the
bottom Grid row on live Wayland; confirm the menu is fully visible and opens
upward when needed. If it is wrong, position via the popup's transient-parent
offset rather than global coordinates.

### 8. Per-opening startup cost of `UseQApplication` — Unverified

The pragma loads QWidgets, the platform style plugin and KIO/KIOWidgets before
the first frame, once per opening. Log deltas from first Wayland message to first
`wl_surface.commit` are noisy but suggest an increase:

| Log | Fan (ms) | Grid (ms) |
|---|---|---|
| before pragma (`stack-focus-*`, `stack-utility-*`) | 172–326 | 196 |
| after pragma (`stack-native-*`) | 298 | 254 |

Measure properly (launch to first commit, warm cache, five runs each) and log
the numbers. Host supervision with a pre-spawned helper is the eventual fix;
this slice only needs the measurement recorded.

### 9. Drag pixmap ignores the preview — Verified, cosmetic

`FileActions::startDrag` uses `QIcon::fromTheme(iconName)` only. Pass the
record's preview path when present so dragged images show their thumbnail.

### 10. Grid hover highlight changed — Verified, confirm intent

`StackItem` in Grid now has `interactive: false`; a disabled MouseArea no
longer updates `containsMouse`, so the hover fill is gone and only the
`selected` ring (driven by `onEntered → select`) remains. Fine if intended;
note it, or restore the fill from `selected`.

### 11. Small items — Verified

- `FileActions::finishPopup()` calls `ActionLifetime::instance()` even without
  a `QApplication`, unlike the constructor guard. Not a crash; make it symmetric.
- `NativeMenuTest.qml` is a timer-paced live probe. `AGENTS.md` discourages
  accumulating probes: either document it in the plan as the live menu gate
  (with the fixture requirement) or fold it into the existing checks.
- The copy at `build/stack-native-menu-test.qml` that produced the passing live
  log used `//@ pragma UseSystemStyle`; the tree version uses
  `RespectSystemStyle`. Both pragma names exist in the Quickshell binary. Re-run
  the tree version live once and keep the log.
- `KFileCopyToMenu` "Browse…" runs a modal dialog inside a triggered slot while
  the top menu's `deleteLater` is pending. Safe today because nested loops defer
  deletion; do not change the menu to direct deletion.
- `FilePointer` uses Manhattan distance for the threshold; Qt uses Euclidean.
  Harmless.

## Acceptance checklist for this slice

All on live Wayland, recorded in `build/` logs and in the plan's progress log:

1. Drag a Fan item and a Grid item into Dolphin (copy lands) and into a second
   application (for example an editor or browser upload). Confirm
   `wl_data_device.start_drag` in the trace, the stack closes after the drop,
   and the process exits once the drop completes.
2. Cancel a drag with Escape and by dropping back on the stack; the stack
   closes, nothing is copied, process exits.
3. Menu: Open, Open With submenu, Copy To submenu, Properties, Move to Trash on
   files in a disposable folder. Confirm each accepted action outlives the
   popup fade and the process exits afterwards (`ps` after the dialog closes).
4. Menu Escape and outside click on the menu leave the stack open; a second
   outside click closes it.
5. Outside click on the desktop, on another window and on the dock closes the
   stack; keyboard focus transfer (alt-tab) still closes it.
6. Fan gap click closes the stack.
7. Rapid open/close/reopen five times without leaked processes.

Use disposable folders for anything that mutates files. Use Downloads read-only.

## Documentation to update

- `docs/stacks-plan.md` progress section: what shipped in this slice, the
  evidence table above, the deferred dock-integration items (guard vs dock,
  process lifetime owner), and the `NativeMenuTest` fixture requirement.
- Remove or fold this handoff into the plan once the checklist passes.
