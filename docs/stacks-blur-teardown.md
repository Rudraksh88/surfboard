# Stack dismissal: shared surface opacity and final-frame submission

2026-09-21, following the user's performance acceptance of `d64569c` and report
of blur teardown artifacts / one-frame retention. Scope: the standalone
Quickshell Fan/Grid lifetime and fade ownership; folder selection, previews,
styling and motion curves are unchanged.

The first frame-ordering-only change was **not visually accepted**: the user
still saw both content and blur retained throughout KWin's exit animation. The
missing contract was `wp_alpha_modifier`, described by the effect's
`docs/surfboard-integration.md` under "Blur fades with wp_alpha_modifier". The
implementation now includes that shared surface fade as well as the frame guard.

## Confirmed ordering bug

The animation's `onFinished` hid the PanelWindow and immediately quit. Setting
progress to zero also set `BackgroundEffect.blurRegion` to null, but Quickshell
stages that update during window polish. Animation completion is not rendering
completion: the final transparent mapped buffer was not submitted before unmap.

A desktop Wayland trace of the committed version showed:

```
last mapped buffer commit
set_blur_region(nil)
layer_surface.destroy
surface.attach(nil)
surface.commit
```

This leaves KWin's close/remnant path with the preceding content frame rather
than a final transparent mapped frame with blur removed.

## Fix

`stacks/native/SurfaceFade` owns the window's `wp_alpha_modifier_surface_v1`.
It stages the animation progress as a uint32 multiplier during Qt's
`beforeSynchronizing`, while the GUI thread is blocked, so the multiplier and
the corresponding buffer geometry are committed together. It starts at zero,
reaches UINT32_MAX at rest, and commits zero again on dismissal. No independent
D-Bus fade or compositor animation timer is involved.

The updated effect couples blur opacity as soon as a surface uses a multiplier
below one; no shape publication is required. It records the committed alpha and
retains that value for closing remnants. This is what prevents an already-faded
window from reappearing for KWin's exit animation. QML item opacity alone cannot
provide that retained surface factor.

Grid's uniform QML opacity animation is replaced by the native multiplier. Fan
keeps its relative per-item stagger (`pose / progress`) while the native factor
owns the common fade, avoiding accidental double multiplication. On a compositor
without the protocol, the original QML fade remains as a fallback; equivalent
blur/remnant behavior is not promised there.

The alpha object is released on native surface teardown before `wl_surface` is
destroyed. The tested path destroys it after the null-buffer unmap commit, so its
protocol-defined reset to one is not committed onto the closing surface. Window
ownership also prevents duplicate alpha objects if Quickshell preserves a native
window during QML reload (reload behavior still needs dedicated live acceptance).

`stacks/native/FrameCompletion` is a small Qt Quick QML module using public Qt
render signals. At animation completion the window stays mapped and arms a
one-shot request. The helper marks its revision after synchronization, then queues
a GUI-thread notification after that frame ends. Only that notification hides
the panel and exits. A frame already in flight when armed cannot complete the
request; cancellation or rearming invalidates queued notifications.

Qt continues to own all drawing and Wayland commits. This uses no blocking GPU
wait, Wayland roundtrip, arbitrary delay, D-Bus change or effect patch. In this
Wayland render loop `afterFrameEnd` follows Qt's buffer commit. It establishes
request ordering on the same Wayland connection, not a presentation timestamp or
an explicit compositor acknowledgement. If a future integration clears D-Bus
state across a second transport, this alone will not establish that ordering.

Closing also stops pending filter/capture timers. Closing before the window ever
maps exits directly, since there is no rendered surface to drain.

## Evidence and limits

- CMake native module build and CTest pass. Two behavioral cases cover a preceding
  in-flight frame, one-shot delivery, cancellation and replacement of a queued
  completion. The tests deliberately simulate render signals to exercise ordering;
  they are supplemented by the real Wayland traces below.
- Fan and Grid both run against the existing desktop compositor and close normally.
  Their traces now show `set_blur_region(nil)`, mapped buffer attachment/commit,
  the completion notification, then layer destruction / null-buffer commit.
- Trace artifacts: `build/stack-close-before.log`,
  `build/stack-close-after-fan.log`, `build/stack-close-after-grid.log`.
- Running effect capabilities reported `api=1`, `remnant-alpha`, enabled alpha
  masking, `alpha-mask-mode=silhouette`, and floor `0.02`. No effect installation,
  restart or global-setting change was performed.
- Additional real Fan/Grid traces (`build/stack-alpha-fan.log` and
  `build/stack-alpha-grid.log`) verify protocol availability, intermediate
  multipliers, full opacity at rest, and a final zero multiplier committed before
  the mapped frame completion, layer destruction and unmap. Alpha-object destroy
  follows unmap and precedes surface destruction, with no intervening commit
  restoring opacity. Both helpers exit normally without protocol errors.
- Empty Grid also advances the native fade with static content and exits normally
  (`build/stack-alpha-empty.log`), covering the case without moving file delegates.
- Native lifetime tests and protocol ordering are verified. The user confirms
  the combined fix removes blur artifacts. A remaining whole-window outline is
  addressed separately below; no frame-rate claim follows from traces.
  Focus/outside-click handling and reopening behavior remain the next planned
  interaction slice.

`scripts/stacks-run.sh` builds the native module on first use or after its sources
change. Ordinary launches skip CMake/build work. Requirements: CMake, a C++17
compiler, Qt6 Core/Quick/Qml/Test/WaylandClient development files, GuiPrivate
headers and wayland-protocols (alpha-modifier XML). GuiPrivate is used only to
obtain Qt's native wl_surface; rebuild against a changed Qt version. Rebuild with
`cmake --build build/stacks-native --parallel 2`; run checks with
`ctest --test-dir build/stacks-native --output-on-failure`.

## Whole-window outline: correct the layer-shell type

The user subsequently identified the remaining edge as the **entire rectangular
popup window**, not individual Fan labels or the Grid's painted border. Leave
the shared glass strokes and their fade untouched.

The running ShapeCorners effect listed the stack as `quickshell quickshell`
(`build/stack-outline-windows.json`). The existing Surfboard class exclusions do
not match that identity. More importantly, [KWin's layer-shell implementation](https://github.com/KDE/kwin/blob/master/src/layershellv1window.cpp)
maps a small set of namespace strings to window types; an arbitrary namespace
such as `surfboard-stacks-quick` becomes a **Normal** window. The installed
ShapeCorners source enables its outlines for normal windows/dialogs by default.
Those compositor-painted outlines have their own lifetime, explaining why the
whole rectangle can remain after our content and blur have faded.

Set `WlrLayershell.namespace` to `utility`. This makes the stack an interactive
utility surface, avoiding normal-window decoration and the installed
`kinetic_scale` effect's normal/dialog animation path. Keep the layer, geometry,
on-demand keyboard focus, input regions and native alpha/terminal commit contract.
No global effect exclusions, compositor restart, or QML stroke changes are needed.
This namespace-to-type interpretation is specific to KWin; explicit user effect
rules can still override the default treatment.

Live Fan/Grid runs using the local Quickshell/native build both exit normally.
`build/stack-utility-fan.log` and `build/stack-utility-grid.log` show the `utility`
namespace, native alpha availability and a zero-alpha mapped commit before
unmap. They retain the blur request during the animation and clear it at zero.
No QML/protocol errors were reported. This verifies the submitted protocol state.
The user subsequently visually verified the outline correction and confirmed no
remaining artifacts (2026-09-21). Blur and outline teardown are accepted on this
desktop with Better Blur DX and ShapeCorners enabled; this does not establish
final appearance or acceptance on other compositor/effect configurations.
