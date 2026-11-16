# Bounded folder stacks — implementation plan

Recorded 2026-09-21. Restart from `df1855eda8777be49f02a496ed5a0133bd2c3226`.
This supersedes the discarded September 17–20 stack/provider implementation and
its full-folder model. A working build or isolated rendering test is not feature
completion. The first acceptance folder is the user's Downloads (8,500+ entries).

## Current state — 2026-09-27

**Works** from packages built from master (package release 34, on the system
`quickshell` 0.3.0) and from a checkout, user-verified on a single
output: folder pins from drops or `surfboard --pin`; per-pin Fan (default 8) or
Grid (at most 50, type-to-filter) with View as / Maximum items menus; cached
image and video previews; native file actions and drag-out (a drop closes the
stack, an abandoned drag leaves it open); the open folder's tile becomes a close
arrow, focus loss dismisses, and zoom/tooltips stay live over the stack; a
pinned folder that cannot be listed still opens and says why; helper startup
failures and open/close deadlines surface as system notifications
([dock notifications](dock-notifications.md)); Open in File Manager
launches isolated through the KIO companion. Packaging:
[layout, dependencies and validation](stacks-packaging.md) and
[the system-Quickshell entry](#quickshell-from-pacman--2026-09-25).

**Grid revamp: done** (2026-09-26 to 2026-09-27;
[plan, measurements and progress log](stacks-grid-revamp.md)). The Grid has the
mockup's size and the dock plate's glass with the tooltip arrow; thumbnail
squares with name, size and kind labels on a shouldered selection fill; a header
with the folder title, a cycling subtitle and a spinner; a glass pill that
blurs what scrolls behind it and whose search button opens a field while the
folder button splits off with gooey spring physics; scrolling under progressively blurred edges with momentum and
rubber-band overscroll; click to select, with a hover highlight; and subdued
messages for an empty folder, an empty search and an unavailable folder. Each
slice and nit round stopped for the user's live review, and the user's own
cosmetic values are in `GridStyle`. Fan keeps its accepted look.

**Pending:**

- Multiple outputs and hot-unplug: verified in the headless KWin rig with two
  virtual outputs at mixed scales, a disabled output standing in for an unplug
  ([details](#multiple-outputs-and-hot-unplug--2026-09-28)). Still open: a real
  second monitor (the user has none), and a native menu or drag open during an
  unplug (the headless KWin has no input devices).
- Fan near a screen edge (known limitation, accepted for now, 2026-09-28): its
  window stays whole on screen, so with the folder tile within about 300 px of
  the left edge or 120 px of the right one, the Fan shifts off its tile (155 px
  with the tile 20 px from the left edge, 77 px at 20 px from the right). A
  centred dock on one wide screen never gets there; a full-width dock on a small
  screen can. Options when it matters: mirror the Fan near the left edge
  (labels on the right, curving the other way), or let the window's transparent
  padding leave the screen (right edge only; untested whether KWin allows it).
- Settings stage: done and user-verified (2026-09-28 to 2026-09-29, package
  releases 30 to 34; [decisions, settings group and progress](stacks-settings.md)).
  Settings → Stacks sets the Grid's glass (Match dock plate or its own) and
  selection colour, thumbnail frames, radius and shadow, video previews and
  their size limit, the Fan's curve, new-folder defaults and the preview cache
  size. Stacks pick up changes on their next opening, without a helper
  restart.
- Fan tilted thin-line beading: open, see the
  [resume note](#resume-note--2026-09-22-tilted-thin-line-beading); the user
  leans towards a custom resampling shader. Since the device pixel ratio fix
  (package release 23) tilted rows render their layers at exactly 2x; whether
  that beads less is the user's to judge live.
- PDF previews: deprioritized by the user (2026-09-26). Last in line, or skipped;
  PDFs keep their MIME icon meanwhile.

**Evidence:** each dated section under [Progress](#progress) and in the
[Grid revamp log](stacks-grid-revamp.md#progress) records its validation and
limits. Progress runs oldest first to 2026-09-27, followed by the Fan styling
and thumbnail notes of 2026-09-22 and 2026-09-23. Live-run logs and captures
are in ignored `build/` directories (`stacks-prepack-review/`,
`stacks-guard-review/`, `stacks-dock-review/`, `stacks-pin-settings-review/`,
`stacks-package-review/`, `stacks-blur-shadow-review/`); Grid revamp captures
and films are in the headless KWin rig's run directories
(`~/dev/surfboard-grid-rig/`, outside the repository, README there).
Regressions: `cargo test`, frontend tests, `stacks/test_*.py` (`test_hosted.py`
is opt-in and needs Wayland), the Node tests `stacks/*.test.cjs` (Fan layout,
label shape, split and scroll motion), CTest in `build/stacks-native` (built by
`scripts/stacks-run.sh --check`), QML tests in `stacks/ui/`. Run the Wayland
tests in the headless rig, not on the live session. Topic detail:
[teardown](stacks-blur-teardown.md), [thumbnails](stacks-thumbnail-coverage.md),
[video](stacks-video-thumbnails.md).

## Product contract

Fan and Grid are quick utilities for recent files, previews, opening, contextual
actions and dragging files into other applications. Both belong in the first
release. They are not a file-manager replacement.

- Grid displays at most 50 files/folders; Fan a smaller configurable, space-aware
  subset (initial default 8). More items remain available through Open in Dolphin.
- Refresh the selection on each opening. No recursive scan, full-folder UI model,
  background indexing daemon, or persistent arrival-history database.
- Order is per pin, from **Sort by** in the folder menu (2026-10-21,
  [stacks sorting](stacks-sorting.md)): Name, Date Added, Date Modified, Date
  Created, Kind. Date Modified stays the default and what pins without a sort
  show: `ls -t`, modified time descending, ties in name order. Date Added has
  no Linux timestamp and comes from the `stat` alone (birth time, or the status
  change after the last write); the earlier arrival-history policy stays
  replaced.
- Desktop entry files show as what they launch (2026-10-21,
  [desktop apps](stacks-desktop-apps.md)): the app's name and icon, kind
  "Application" (or "Web link"), sorted and filtered by that name; a click starts
  the app through KIO, with KDE's trust check. Entries KIO would open as text
  stay plain files.
- Hidden entries are off by default. Local folders, mounted paths, and symlinked
  folders use the same adapter. Unavailable/denied/empty are explicit states.
- Grid type-to-filter searches folder entry names before selecting the best 50
  matches, asynchronously and debounced. It does not construct a full-folder UI
  model. Fan has no search. Escape clears Grid filtering first, then dismisses.
- Choose Fan/Grid in settings or the folder pin menu. No in-popup mode switch.
- Opening a child folder launches the file manager. Native single-file menus and
  drag-out are required; recursive navigation and drop-in defer. Multi-selection
  in the Grid was lifted on 2026-10-25 ([stacks-grid-multiselect.md](stacks-grid-multiselect.md)).
- Preserve existing window-count badges. Unread providers and an external plugin
  framework are not dependencies of this work.

## Small data path

Use a short-lived utility adapter launched asynchronously by Quickshell. Python
`os.scandir` plus bounded selection and JSON is an initial implementation choice:
the same metadata task as the shell snippet, with safe filename transport and no
shell interpolation. Keep only N candidates, enrich only the selected records.
It must accept folder/limit/filter arguments independently of the UI.

The directory must be examined to determine a correct newest selection; `head`
does not avoid that work. Keep enumeration away from UI/animation threads. Emit
the selected names/URIs promptly, then deliver thumbnail updates by item identity.
Cancel the previous utility when a request is superseded; tag responses with a
generation and reject stale updates. Time out stalled requests. No process per
directory entry and no more than 50 preview candidates per request.

## Thumbnails

- Use a small Surfboard-owned disk cache, initially 64 entries / 32 MiB across
  folders, 256px previews. Limits apply across openings, not just one popup.
  Since 2026-09-28 its size is a setting (64 MiB by default, about 1,024
  previews), pruned once per run: [stacks settings](stacks-settings.md).
- Key by source identity/path, modification time, size and preview dimensions.
  A changed file is a miss even at the same path. Validate the source again after
  decoding; do not publish a preview of a replaced file as current.
- Generate only selected previews. Emit icons/names before preview completion;
  reopenings reuse valid cached results. Use atomic writes and prune oldest usage.
- First runnable slice: static PNG/JPEG/WebP and other Pillow-supported still
  images, correct EXIF orientation, preserved alpha, bounded image dimensions.
- Video slice (2026-09-23): bounded FFmpeg keyframe extraction and shared
  filmstrip presentation are implemented and user-verified (2026-09-23).
  FFmpeg + ffprobe are optional runtime tools (`ffmpeg` package); absent tools
  retain icons for uncached videos. Failed files have bounded, signature-keyed
  skip markers, retried after modification or 24 hours. Markers have their own
  256-entry cap, pruned oldest-first by mtime; they count toward neither the
  64-preview limit nor its 32 MiB byte budget. See the review below.
  [Backend comparison, limits and evidence](stacks-video-thumbnails.md).
- Still pending: validated freedesktop-cache reuse and KDE thumbnail generation
  for PDFs/other supported formats, bounded concurrency and cancellation. PDFs are
  deprioritized (2026-09-26): last, or skipped. An
  unsupported/corrupt file keeps an appropriate theme icon and cannot kill the UI.
- Video size limit (user direction, 2026-09-23): source files larger than 500 MB
  (500,000,000 bytes) keep their video MIME icon. Check size before cache lookup
  or extraction; do not generate or display video previews above the limit,
  including previously cached previews. Exactly 500 MB remains eligible. Cover
  below/at/above the boundary in tests; this limit is specific to video previews.
  Since 2026-09-28 the limit and video previews themselves are settings
  (Settings → Stacks → Video previews; 500 MB stays the default), see
  [stacks settings](stacks-settings.md).
- Never write into the source folder. Test file changes/actions in disposable
  directories; use Downloads read-only for acceptance and performance evidence.

## Presentation and ownership

Quickshell 0.3.1 hosts only stacks. Existing Rust/GTK/WebKit dock helpers stay
unchanged during this slice. A small launcher supplies folder, view, output and
anchor. Initial standalone invocation must remain usable for visual review;
folder-pin wiring follows once the real-folder view is accepted.

Suggested focused files (keep responsibilities, not arbitrary abstraction):

```
stacks/folder/                   Rust adapter (surfboard-stack-folder, since
                                 2026-09-29; it replaced folder.py, previews.py
                                 and video_previews.py): selection and
                                 streaming protocol, preview cache, image
                                 previews, video keyframes
stacks/ui/shell.qml              Quickshell window/session composition
stacks/ui/FolderSource.qml       async process, generations, timeout
stacks/ui/FocusDismissal.qml     dismiss after established window focus is lost
stacks/ui/FanView.qml            curved bounded layout and reversible motion
stacks/ui/GridView.qml           bounded grid, filter and keyboard selection
stacks/ui/StackItem.qml          preview/icon, identity, activation/drag gestures
stacks/ui/surfaces/              shared shape, label/plate styling and geometry
scripts/stacks-run.sh            argument-safe development entry point
```

Shared surfaces expose fill/color, squircle radius and corner ratio, outline,
glass highlight/specular parameters, optional arrow position/height/half-width,
shoulder rounding and tip rounding. Fan labels use the arrowless tooltip variant;
Grid uses the plate/popup variant with the established tooltip arrow construction.
Use the existing tooltip's rounded shoulder/tip equations, not a new triangle.
All new stack surfaces consume one implementation; adapting existing native
helpers to shared data is a later deliberate migration, not a claim that QML
components can directly replace their renderers.

Blur is compositor-owned. Quickshell provides ext-background-effect regions;
the updated Better Blur D-Bus contract provides analytic or alpha masks. Read
the fork's current capabilities rather than assuming the older alpha threshold.
Silhouette masking includes in-surface shadows: do not ship soft shadows inside
an alpha-blurred surface. Shadow implementation must prove separate coverage
(compositor shadows or analytically clipped blur) before enabling it. Painted
geometry and blur parameters must share resolved values. Do not change desktop
effect settings, install an effect, or restart KWin to make a test pass.

Thumbnail exception (2026-09-23): the user added and explicitly accepted the
same-surface drop shadow and requested committing it. Preserve that treatment;
it does not exclude shadow pixels from alpha blur. See the
[thumbnail review](stacks-thumbnail-coverage.md#accepted-styling-and-review).

Native menus and drag are an early integration gate. Reuse KDE file actions and
Qt native URI drags through a focused QML/native bridge where needed; do not
reimplement a file manager in JavaScript or promise full menus from `xdg-open`.
Keep menus outside stack alpha/shadow treatment. Accepted file jobs and launched
apps must outlive popup closure. Active drag sources must survive until completion.

## Delivery and acceptance

1. **Real-folder visual slice:** this plan, bounded adapter/cache, reusable label
   and panel surfaces, runnable Fan/Grid with real image previews. Test Downloads
   immediately. Record counts, selection time, cache hit/miss work, and screenshots.
2. **Usable interactions:** drag into Dolphin and another app; full native file
   menus including submenus; PDF/video thumbnails; outside click, Escape, keyboard
   focus and rapid close/reopen. Validate shadow exclusion and arrow matching on
   actual Wayland. These are first-release requirements, not optional polish.
3. **Dock integration:** typed folder pins, per-pin view/limit, anchor/output
   transfer, helper supervision and packaging. Keep host/frontend changes thin.
4. **Acceptance:** intended reference appearance, fractional-scale crispness,
   smooth repeated open/close/reversal, bounds near screen edges, correct cache
   invalidation, unavailable folders, and large folders. Record what is measured
   separately from user visual acceptance. Both Fan and Grid must pass.

Run meaningful pure tests for selection limits/order/unusual filenames, stale
responses and cache invalidation/eviction. Run QML scene checks and live Wayland
checks for changed UI behavior. Full Rust/frontend suites are required when those
components change, not for independent Python/QML changes. No new probe framework
or general plugin infrastructure before the utility is accepted.

## Progress

- Pause checkpoint (2026-09-21) resolved 2026-09-22: native interactions are
  committed as `25cfc73`. The light-glass Fan appearance stays parked at
  `cda6957` on `parked/fan-light-glass-2026-09-21` (that branch's
  `docs/stacks-appearance.md` describes it; the file is not on master). Its
  accepted layout (curve, tilt, gaps, motion, window sizing)
  is restored on master; its palette is not. Fan labels now use the dock
  tooltip's own painter through shared components; see
  [Fan pill styling](#fan-pill-styling--2026-09-22).
- Plan and first standalone slice implemented. Fan/Grid, shared GlassSurface /
  FileLabel / rounded-arrow geometry, bounded selection, streaming previews, Grid
  filtering and file activation are present. Native menus, drag-out and explicit
  outside-click dismissal are implemented (validation below). Folder pins,
  output selection, shadow treatment,
  animation reversal via host requests and PDF generation remain unfinished.
  Video generation and filmstrip presentation landed in the working tree on
  2026-09-23; [validation and remaining limits](stacks-video-thumbnails.md).
- Grid uses at most 50 visual records; the inactive presentation creates no item
  delegates. Fan uses the configured/space-limited subset plus its overflow action.
- Desktop Wayland startup and content capture pass for both views. All 46 image
  candidates among Downloads' selected 50 receive previews after enabling native
  JPEG reduced-resolution decoding before enforcing the decoded-pixel limit.
  The other four entries use icons. This is not final appearance acceptance.
- Six Python tests pass, including an 8,600-entry fixture, filtering before the
  result cap, unusual filenames, symlinked folders, cache hits/replacement/corrupt
  entries, alpha preservation, JPEG reduced decoding and count/byte eviction.
  `stacks/ui/SourceTest.qml` passes under the local Quickshell runtime, verifying
  a replacement query and rejection of a superseded generation's error response.
- Downloads now contains 8,970 visible entries. A warm adapter invocation selected
  50 in 35.93 ms, delivered 46 cache hits, generated zero previews, and finished
  in 53.51 ms. These are adapter timings, not popup presentation latency or FPS.
  The initial partially populated cache run generated 30 previews in ~3.54s;
  15 previously rejected large JPEG previews subsequently generated in ~1.71s.
  No source files were changed. Artifacts live under ignored `build/`.
- Blur currently uses Quickshell's ordinary covering request and the desktop
  effect's default eligible-window alpha path; explicit D-Bus shape publication,
  capability negotiation, restart recovery and dismissal-remnant validation are
  still integration work. No global effect settings or installed library changed.
- Follow-up: [surface fade and final-frame teardown](stacks-blur-teardown.md)
  now uses `wp_alpha_modifier` to fade content and blur together and latch zero
  for KWin's closing remnant. The panel stays mapped through the terminal commit.
  The earlier frame-ordering-only fix did not pass user testing. Combined native
  fade/commit traces pass for Fan/Grid; the user confirms blur artifacts are gone.
  Remaining whole-window rectangle led to a window-type correction: use KWin's
  `utility` layer-shell namespace so normal-window effects do not outline the
  transparent popup bounds. Both views pass launch/teardown traces. The user
  visually verified the correction: no remaining blur or outline artifacts.
- There are no in-surface soft shadows, to avoid the known blurred-shadow issue.
  Glass/specular controls are initial shared parameters; the native helpers have
  not yet been migrated and final appearance is not accepted.

### Focus and keyboard interaction follow-up

The verified fade/teardown checkpoint is committed as `96c0eb9`.

- Fan/Grid now dismiss through the existing fade when their window loses focus.
  `FocusDismissal.qml` arms only after initial focus, rechecks a loss on the next
  event-loop turn, and discards queued dismissal when disabled or focus returns.
  Closing disables content input and stops outstanding folder/filter work.
- Grid keeps keyboard selection by file identity across replacement results.
  If the selected file disappears, choose the first result; empty results have
  no activation target. Arrows, Home and End reveal the selected row. Tab moves
  between the filter and results; Down from the filter returns to the results.
  Enter works from either location. Shift-modified printable text can start a
  filter. Escape clears a filter first, then dismisses.
- Query edits immediately invalidate/cancel the old worker before the debounce
  delay, so old results cannot be accepted during that interval. Old cells and
  keyboard activation are disabled until replacement selection arrives; preview
  generation does not block activation once selection is ready.
- `InteractionTest.qml` passes under the local Quickshell runtime with QtTest:
  stable identity across reorder/shrink, empty results, activation during pending
  filtering, startup/transient/lost focus, and actual Qt keyboard events for
  navigation, uppercase filtering, Enter and two-stage Escape. Run with
  `QT_QPA_PLATFORM=offscreen quickshell --path stacks/ui/InteractionTest.qml`.
  `SourceTest.qml` also passes, including stale responses during the debounce gap.
- Live Wayland runs for both views received keyboard focus and dismissed on focus
  transfer to a small test window. Traces `build/stack-focus-fan.log` and
  `build/stack-focus-grid.log` show focus leave followed by the final zero-alpha
  mapped commit and unmap. No QML/protocol errors; the known missing Quickshell
  desktop-file portal warning remains. No compositor configuration was changed.

The user verified these interaction changes and confirmed they behave as expected.
At that checkpoint they also confirmed two remaining dismissal cases: panel/dock clicks that do not
transfer focus, and clicks in transparent gaps between Fan items, leave the stack
open. Both belong in outside-click acceptance checks. Desktop-click behavior has
not been separately confirmed.
Native menus and active drags must join the popup's interaction lifetime before
landing, so their focus changes do not prematurely end a menu or drag. Rapid
host-driven reopen/reversal remains part of dock integration, not this standalone
one-opening-per-process slice. Final appearance and native file actions remain open.

Outside-click follow-up: the current layer surface observes focus changes only.
Quickshell's `PopupWindow.grabFocus` supports outside-click dismissal, but its
`onClosed` path hides the popup directly. [KWin's popup dismissal](https://github.com/KDE/kwin/blob/master/src/xdgshellwindow.cpp)
also destroys the compositor window when sending `popup_done`. Therefore simply
swapping window types is not equivalent to our verified client-owned exit fade.
The native follow-up below resolves outside-click ownership with separate input
surfaces, retaining the existing stack surface and terminal alpha/commit ordering.

### Native interactions follow-up — 2026-09-21

Focus/keyboard checkpoint: `7244b93`. Native follow-up accepted by the user for
commit; visual tuning begins from this verified interaction state.

- `FileActions` asynchronously stats only the captured local URI (including MIME
  metadata through the KIO worker), then builds KDE Open/Open With, clipboard,
  Rename, Trash/Delete, service, Copy To/Move To and Properties actions. Both
  ordinary activation and menu Open use `KIO::OpenUrlJob`.
- `ActionLifetime` retains accepted KIO jobs, dialogs and owned clipboard data
  after the stack fades. Menus delete asynchronously so nested dialog handling
  remains valid. Reopening can create another process while an earlier opening
  owns a job/clipboard. Third-party actions that launch work without a tracked
  delegate are not generically covered; no arbitrary timeout kills accepted jobs.
- Shared `FilePointer` captures identity at press. Grid prevents Flickable from
  stealing vertical file drags. Native URI drags use a bounded cached preview or
  theme icon; the source stays alive until drop/cancel, then the stack closes.
  Fan overflow remains an activation-only Open in Dolphin action.
- User chose **dismiss only**: the first outside press is consumed. Transparent
  per-output Overlay windows cover outside input; the Fan window handles its
  transparent gaps. Guards disappear during native menus/drags; focus dismissal
  is suspended for those interactions. Grid panel blank space stays interactive.
- User reported full-screen blur that disappeared with the menu and returned
  afterward. The guard requested no blur, but Better Blur DX's configured
  `BlurNonMatching` force-blurred it. `OutsideClickGuard` now uses the existing
  `SurfaceFade` at constant zero: the effect honors `wp_alpha_modifier` even for
  forced blur, independently of input regions. No compositor settings changed.
  This relies on the updated effect's alpha contract; transparent pixels alone
  cannot opt out of arbitrary compositor force-blur rules.

Evidence and remaining acceptance:

- Native build and both CTest executables pass. Five file-action cases cover
  captured unusual URLs/clipboard, cancellation, Copy To/Move To submenu and
  Properties lifetime, accepted copy lifetime, and drag-source lifetime.
  Mutations use temporary fixtures. QML interaction checks pass, including
  vertical Grid drag vs scrolling, captured press identity and focus suspension.
- User verified actual drops from Fan and Grid into Dolphin and another app:
  **drops succeed and the stack closes**. Offscreen QDrag alone did not establish
  that result. Escape-cancel and dropping back onto the source still need live
  acceptance.
- `NativeMenuTest.qml` exercises the production shell on Wayland: native popup
  grab, Escape, restored outside guard, dismissal through the terminal frame.
  Bottom-edge runs in both views fit the menu body within the 1920×1200 logical
  output (1.5 scale). These use Qt-injected events. User subsequently verified
  the guard fix and expected dismissal behavior; final native menu appearance
  and shadows remain part of visual acceptance.
- `build/stack-native-zero-guard-{fan,grid}.log` verifies zero alpha precedes the
  first mapped buffer on both the initial and post-menu guard surfaces. Neither
  requests blur. Menu dismissal and guard dismissal still pass. User visually
  verified the full-screen blur fix: all behaves as expected.
- Menu opening follow-up: user reported blur appearing only after hover. The
  earlier trace confirmed the style's blur request followed the last opening
  commit, leaving double-buffered state pending. `FileActions` now initializes
  KDE's effect connection at construction via `KWindowEffects::isEffectAvailable`.
  Capability discovery happens while the stack opens; the style still owns its
  blur region and shadow exclusion. No redraw timers or manual surface commits.
  Native build and both CTest executables pass. New live Fan/Grid traces
  `build/stack-native-menu-initial-blur-{fan,grid}.log` show a full menu damage and
  mapped commit 1.3ms / 2.0ms after the blur request without pointer motion;
  menu dismissal and guard restoration still pass. This fixes the indefinite
  wait for hover; it does not assert blur precedes the very first mapped buffer.
  User visually verified menu blur now appears without hover.
- Live execution of every action (including destructive confirmation and Open
  With), multi-output behavior and final style remain open. Tests and build
  success do not imply complete feature acceptance.
- Five sequential launches per view with the three-text-file fixture all exited
  successfully through terminal frame submission. Wayland protocol initialization
  to first mapped stack commit: Fan 250–288ms (median 268ms), Grid 263–296ms
  (median 285ms). Logs: `build/stack-reopen-{fan,grid}-{0..4}.log`. These are
  current warm-process-launch observations, not click-to-visible latency, a
  controlled before/after comparison, FPS, or host-driven reversal acceptance.

Run the live menu check with a disposable folder containing `one.txt`, with the
pointer parked where the stack maps (its popup needs an input serial):

```sh
QML_IMPORT_PATH="$PWD/build/stacks-native" \
SURFBOARD_STACK_FOLDER="$PWD/build/stack-native-fixture" \
SURFBOARD_STACK_BACKEND="$PWD/target/debug/surfboard-stack-folder" \
SURFBOARD_STACK_VIEW=fan SURFBOARD_STACK_TEST_BOTTOM=1 \
quickshell --path stacks/ui/NativeMenuTest.qml
# Repeat with SURFBOARD_STACK_VIEW=grid.
ctest --test-dir build/stacks-native --output-on-failure
```

Original standalone boundary (addressed by the first dock slice below):
coordinate input exclusion/host dismissal with
the dock's hover, zoom and edge trigger; the standalone full-screen catcher
currently intercepts those inputs while open. It also allocates a static output-
sized Qt Quick buffer per screen. Helper reuse/supervision, output transfer and
reversal belonged to the host integration slice. Do not remove the user-approved
first-click consumption policy as an incidental integration fix.

### First dock integration slice — 2026-09-24

Implemented and user-accepted (2026-09-24). The user installed the build,
verified the first slice and reported: "Works flawlessly." This closes the
normal-session acceptance checkpoint; multiple-output/hot-unplug coverage was
not separately identified in that report.

- Existing external folder drops and `surfboard --pin /absolute/folder` create
  stable folder pins (`kind: "folder"`, `source.path`). Local `file://` URIs and
  symlink aliases are canonicalized/deduplicated; invalid mixed batches persist
  nothing. Folder pins cannot claim Dolphin or other application windows.
  They use the folder theme icon/basename, retain existing presentation overrides,
  support reorder/unpin, and offer Open Fan / Open in File Manager. Middle-click
  opens the directory in the default file manager. Portable preset exports still
  omit machine-local folder pins.
- A click sends the pin id and resting dock anchor. `src/stacks.rs` resolves the
  dock's actual GDK output connector and output-local logical x; y uses the same
  screen-edge conversion as tooltips/task previews. The accepted Fan layout
  clamps near edges. This slice uses Fan's existing eight-item default; per-pin
  view/limit controls follow separately.
- One lazily started helper reads bounded NDJSON requests through `HostChannel`.
  It remains resident while hidden. Every opening refreshes the bounded source;
  superseding work cancels the adapter and rejects old generations. Same-folder
  close/reopen reverses the current animation; folder/output replacement waits
  for the previous zero-alpha frame before remapping. Standalone launching still
  works and retains its prior exit behavior.
- Request tokens prevent an old close from releasing the new popup's visibility
  lease. The dock stays visible through final-frame submission; existing zoom
  easing returns to rest and hover/tooltips/task previews are suppressed while
  the stack owns interaction. The outside guard continues consuming the first
  outside press, including on the dock: pressing the open pin dismisses it;
  another press can reopen it. The dock is deliberately not punched through the
  guard, so another app cannot launch from that dismissal press.
- Popup dismissal cancels pending native menu lookup and closes menus while
  preserving accepted jobs, dialogs, clipboard ownership and active drag sources.
  Host EOF dismisses and then waits for accepted work before helper exit. Process
  EOF/crash releases dock state and the next open spawns a new helper; startup has
  a five-second readiness deadline. Frontend reload dismisses its previous Fan.
- Accepted thumbnails, filmstrips, shadows and pill styling are unchanged.

Validation: `cargo test` (139 host + 10 plate + 10 tooltip tests), debug/release builds,
all 15 frontend test files and production build, all four native CTest suites
(including reusable menu cancellation), 19 Python backend tests, Fan layout test,
and the opt-in `stacks/test_hosted.py` Wayland regression pass. The native KIO
tests require access to session worker sockets; the sandbox-only run cannot
create those sockets and is not a feature failure.

On eDP-1 at 150% scale, the hosted regression verifies reuse, close reversal,
folder replacement, cancellation of a queued replacement, unavailable output,
missing-folder error display, and host EOF. The existing production Fan native
menu test also passes: menu open, Escape, guard restoration, consumed outside
press and terminal-frame dismissal. An isolated dock with disposable config/pins
and the actual built frontend/host passes folder-button open, toggle-close,
reopen, helper crash and recovery on the next click. Evidence:
`build/stacks-dock-review/events.json` and `host.log`. That isolated D-Bus session
lacks the normal KWin window-management grant/effect service; it establishes the
host/frontend/helper round trip, not normal-session blur, input or visual acceptance.

Re-run the hosted regression with a real output connector:

```sh
STACKS_TEST_OUTPUT=eDP-1 python3 -m unittest discover -s stacks -p test_hosted.py
```

Scope boundary: the host currently launches the checkout's `stacks/launch.py`
and its existing `build/stacks-native` module/local Quickshell, with the launcher
retaining its system-Quickshell fallback. Build that native module before dock
testing; Cargo does not package/build it yet. Agent-run validation used disposable
config/pins and left the installed dock and desktop-effect settings untouched;
the user subsequently installed and verified the build. Packaging/resource discovery,
live tooltip-setting updates in the resident helper,
PDF previews and dedicated Grid polish remain pending. The helper keeps the
tooltip settings supplied at startup; no pill rendering or style values changed.
Normal-session behavior is now user-accepted. Multiple physical outputs/hot-unplug
remain unconfirmed; there was only one connected output for the agent-run checks.
The accepted fullscreen outside guard retains
its existing per-output buffer allocation.

### Per-folder view and item limit — 2026-09-24

User-verified, including Fan's viewport item cap; this follows the accepted first
dock slice above. The user also confirmed the Fan Escape follow-up below.

- The native folder-pin menu uses the requested **View as** section heading,
  with exclusive Fan/Grid choices. **Maximum items** offers Default and
  1, 5, 8, 10, 15, 20, 30 or 50. A valid custom count already stored in the pin
  also appears checked in that submenu. The open action reads Open Fan/Open Grid.
- Preferences persist on the stable folder pin as optional `stack.view` and
  `stack.limit`. Old pins remain Fan/default. Default means 8 in Fan and 50 in
  Grid; explicit counts survive view changes. Fan retains its screen-height
  bound and overflow action; Grid never selects more than 50. Source enumeration,
  decoding, shared cache bounds and deferred appearance toggles are unchanged.
- Typed commands validate the folder id and limit, save atomically, then publish
  the new pin state. A failed save leaves live preferences untouched and uses the
  existing error notice. Stored malformed preference values fall back safely or
  clamp to the supported range. Other folder pins and app pins are unaffected.
- The host supplies view/limit on each open. The resident helper waits for the
  previous zero-alpha frame when changing view, then refreshes the bounded source.
  A new Grid opening clears its prior filter, selection and scroll; filtering
  within an opening retains keyboard focus. Pill and thumbnail styling are untouched.
- The dock's retained-tile comparison includes folder preferences. The isolated
  end-to-end check caught this omission initially: storage updated but the menu's
  checkmark stayed stale. The comparison fix and its regression are included.

Validation: 161 Rust tests (141 host, 10 plate, 10 tooltip), debug/release builds,
16 frontend test files and production build, 19 Python backend tests and the Fan
layout test pass. The opt-in hosted Wayland test passes on eDP-1: Grid selects 5,
a request above 50 selects 50, and the same helper switches back to Fan with a
three-item limit, alongside the existing reversal/cancellation checks.
`InteractionTest.qml` passes offscreen, including session reset. Its Wayland
attempt failed at synthetic End-key navigation before the new reset check;
that run is not evidence of live keyboard acceptance.

An isolated dock with disposable configuration verifies generated menu specs,
injected menu-result dispatch, updated checkmarks, view changes that retain an
explicit count, Default restoration and the actual saved pin contents. Evidence:
`build/stacks-pin-settings-review/events.json` and `host.log`. Menu selections
were injected synchronously because the ungrabbed test menu could dismiss before
delayed selection; this does not replace real pointer/keyboard menu acceptance.
Disk reload/default migration and save-failure behavior have Rust regressions.
The user verified the installed controls and viewport item cap, reporting only
that Fan Escape did not dismiss while Grid worked. The live production-shell
regression reproduced retained focus in the hidden Grid after switching to Fan.
Each opening now explicitly focuses Grid or Fan's parent Escape handler, including
error surfaces and reversed closes. `ShellKeyboardTest.qml`, run by the opt-in
hosted suite, passes on Wayland: first/reopened Fan, Fan after Grid, and an error
Fan transferred from Grid all dismiss through their terminal frame; Grid still
clears its filter on the first Escape and dismisses on the second. These keys are
QtTest-injected into the live shell; the user subsequently confirmed the Escape
fix in their session. No real pins or installed binaries were changed by these checks.
Packaging/resource discovery is the next stage.

### Pre-packaging hardening: startup failures — 2026-09-24

The review handoff pauses packaging for ordered hardening items. Item 1 is
accepted for commit; the remaining items follow separately.

- A helper exit before `ready`, the five-second readiness timeout, and launcher
  lookup/spawn/open-write failures release the dock's visibility hold and publish
  an error through `stackState`. The frontend displays it using the existing
  presentation notice. Startup diagnostics remain in the dock journal.
- Retirement invalidates the process generation, so an exited helper's pending
  readiness timer cannot emit a duplicate notice or affect a replacement. The
  next click starts a fresh helper; successful helpers remain resident.
- `SURFBOARD_STACK_TEST_LAUNCHER=/absolute/path/to/fixture.py` is an explicit
  **test-only** override, invoked with `python3 ... --host`. Without it, the
  checkout launcher remains the only path. An invalid override fails visibly;
  it never falls back to an unrelated installed UI. This is not resource discovery.

Live evidence: `build/stacks-prepack-review/run.py` starts an isolated dock with
disposable pins/config/cache on Wayland. A launcher exiting 1, one withholding
`ready`, and a missing launcher each produce exactly one error with `open:false`;
`events.json` records the rendered notice text and nonzero DOM bounds. Restoring
the launcher and clicking again opens the real Fan, confirmed by its content
capture in each case. Each replacement remains open past the retired timer's
deadline without another notice. `host.log` records the host errors. Clicks are
injected through the real folder button; this establishes the host/frontend
round trip and rendered notice, not user visual acceptance or pointer testing.
The harness retires only its own hidden helper between independent failure cases.

Validation: 161 Rust tests and debug build, all 16 frontend test files and
production build, 19 backend tests, both hosted Wayland regressions, four native
CTest suites, and ten thumbnail QML test results pass. The frontend build retains
its three existing accessibility warnings. No installed binaries, real pins,
styling or outside-click behavior were changed.

### Pre-packaging hardening: request deadlines — 2026-09-24

Item 1 is committed as `d141c53`. Item 2 is accepted for commit:

- `Requests` tracks `shown` and closing state for the current token. An open
  must report `shown` within eight seconds; a close must report `closed` within
  three. Closing initiated by QML (Escape/focus/outside press) also arms the
  terminal-frame deadline. Previews can continue streaming after `shown`.
- Timer callbacks check both the request generation and the helper generation.
  Reopening invalidates old timers, late `shown` cannot cancel a close deadline,
  and duplicate close commands/reports cannot restart its clock. Idle closes
  and completed/unavailable requests have no active deadline.
- Expiry logs and shows the error, retires that helper through the existing
  shutdown path and publishes `open:false`, releasing the dock's visibility hold.
  Shutdown closes stdin and waits asynchronously; it does not kill accepted
  file jobs or drags. A helper stopped with SIGSTOP remains stopped until resumed,
  then consumes EOF and exits. The next click spawns a fresh helper. Successful
  helpers remain resident; no idle exit, cache trim or hide-time teardown added.

Live evidence: `python3 build/stacks-prepack-review/run.py --deadlines` runs an
isolated dock with disposable configuration/folder/cache and the real helper.
After a normal open/close establishes readiness, SIGSTOP freezes the hidden
helper. The injected folder click holds the dock, then releases it after
**8.013 s** with the opening-timeout notice. After SIGCONT, the old process exits;
the next click opens a replacement, confirmed by its content capture. Stopping
that shown helper and sending Escape through the frontend releases the dock after
**3.041 s** with the closing-timeout notice. Resume/EOF/next-click recovery passes
again. Four 70 ms close/reopen reversals with duplicate close commands pass; the
final shown opening stays open another 8.5 s without a spurious timeout.
Evidence: `build/stacks-prepack-review/deadline-events.json` and
`deadline-host.log`. Inputs are injected into the real frontend; this verifies
the host/helper lifecycle and notice, not manual pointer/keyboard acceptance.

Validation: 164 Rust tests (144 host, 10 plate, 10 tooltip), debug build,
19 backend tests and both hosted Wayland regressions pass. Three new unit tests
cover current/stale shown acknowledgements, close/late-reply/reopen ordering,
and helper-initiated close through its terminal frame. Source changes are limited
to the host lifecycle module; frontend/QML/native rendering remain unchanged.
Launch isolation (item 3) follows separately.

### Pre-packaging hardening: folder launch isolation — 2026-09-25

Item 2 is committed as `ac80e0c`. The user verified item 3 and accepted it for commit:

- The folder-pin Open in File Manager action and middle-click resolve the
  default `inode/directory` handler, strip the `.desktop` suffix and use
  `launcher::open_uri`. The existing KIO companion handles activation and
  launch isolation. `main.rs` remains a thin adapter to `launcher::open_folder`.
- Only a missing desktop handler uses the prior asynchronous GIO fallback,
  with an explicit journal message. A companion failure does not trigger an
  unisolated fallback. Source folder paths still pass through GIO URI encoding.

Live evidence: `python3 build/stacks-prepack-review/launch.py` injects a
middle-click into the real folder-pin button on Wayland. Disposable configuration
sets a temporary default desktop entry that starts a fresh Dolphin, so the test
also verifies handler selection rather than a hard-coded Dolphin id. Its folder
path includes spaces, `#`, an apostrophe and Unicode; KIO's local-path expansion
arrives intact. `systemctl --user status` places Dolphin PID **1468423** in its
own `app-surfboard\\x2ddirectory\\x2dreview@….service` under `app.slice`, outside
the temporary dock service's control group. Restarting that entire dock service
changes the dock PID **1468104 → 1468436**, while the same Dolphin PID/start time
and app unit survive. Evidence: `build/stacks-prepack-review/launch-events.json`,
`launch-unit-before.log`, `launch-unit-after.log` and `launch-host.log`.

The test dock and Dolphin use a private D-Bus session to avoid the installed
singletons; a test-only companion wrapper restores the normal session bus for
the real KIO launcher's access to the user manager. Only disposable test services
are restarted/stopped. This verifies the launch path and process ownership, not
manual middle-click/activation acceptance in the normal desktop session.
The no-handler fallback was reviewed but not forced in this live check.
All 164 Rust tests and the debug build pass; frontend and native code are unchanged.
The user subsequently verified the change in their session. Item 4 requires agreement on outside-click behavior
before removing the fullscreen guard; packaging remains deferred.

### Pre-packaging hardening: outside-click guard removal — 2026-09-25

Item 3 is committed as `77e6cf8`. Item 4 follows the behavior the user agreed,
after the macOS dock: while a folder's Fan/Grid is open, that folder's dock tile
becomes a close arrow and clicking it closes the stack. Other dismissal is focus
loss. Outside clicks now reach their target; the earlier user-approved policy of
consuming the first outside press is intentionally replaced. Clicks that do not
move keyboard focus leave the stack open: empty dock areas, the dock's other
keyboard-less surfaces, and panels. The user verified the change live and accepted it
for commit (2026-09-25), including the close tile's match to the reference.

- `OutsideClickGuard.qml` is deleted, so the helper no longer maps a fullscreen
  overlay per output. Fan gaps still dismiss locally.
- `frontend/src/lib/stack-control.js` shows the arrow on the pin the host
  publishes. It reverts as soon as closing starts, and at once on an arrow
  click, so a click during the close animation reopens and the helper reverses.
  A press on the arrow is captured: a dismissal between press and release cannot
  turn the release into a reopen. Pressing the arrow does not start a drag.
- The tile is `frontend/src/assets/stack-close.svg`, drawn through the dock's
  icon canvas pipeline like every other icon. Its squircle is a superellipse
  (n 4.5) at 93% of the canvas, fitted to the pinned icons at 0.99 overlap. It
  has a translucent white fill (40% to 14% top to bottom), a top-left specular
  rim, and the reference's chevron proportions. One deviation: the reference's
  dark chevron is illegible on this dark plate, so the chevron is white;
  changing its `stroke` restores the dark one. The startup decode and idle rung
  warmer include the arrow, and a folder pinned later warms its resting raster.
- No separate blur behind the tile: it sits on the dock plate, which is already
  blurred. Blurring the icon surface itself would need blur-region work there.
- A reopen during a focus-loss dismissal now waits for the unmap, through the
  existing transfer path. KWin refocuses a layer surface only when it maps; the
  real-input check below found that an in-place reversal came back unfocused
  and then ignored outside clicks and Escape. Arrow and Escape closes keep
  focus, so those still reverse in place.

Real input (`build/stacks-guard-review/drive.py`, ydotool on eDP-1 at 150%, two
test layer surfaces, disposable folder): all 14 checks pass. A keyboard-less
surface, like the dock, receives the press and the stack stays open. A focusable
surface receives the press and focus loss dismisses through the terminal frame.
Each remap regains keyboard focus, and a real Escape dismisses. A reopen after a
focus-loss close arrives focused and dismissible; a host close plus reopen still
reverses without unmapping. Logs: `drive-log.json`, `drive-results.json`.

Isolated dock (`build/stacks-guard-review/dock.py`, two disposable folder pins,
clicks injected into the real frontend): the arrow swaps in with the label
"Close Fan — <name>". An arrow click closes and the tile reverts before any host
report. Nine rapid clicks end open and eight end closed, with no errors or
deadline notices. Opening the other folder moves the arrow. WebKit's rendered
tile raster: `tile-arrow-shown.png`; events: `dock-events.json`.

`NativeMenuTest.qml` passes for Fan and Grid on Wayland. It now needs the pointer
parked where the stack maps: a Wayland popup needs an input serial, which the
guard supplied incidentally; a real right-click supplies its own. Its outside
step maps a normal window and expects focus-loss dismissal through the terminal
frame. The earlier synthetic outside-press assertion proved nothing and is gone.

Resident helper memory, client-deduplicated DRM figures (MiB), guard at `77e6cf8`
versus this change. Single runs of `build/stacks-prepack-review/memory.py`:

| stage | PSS before / after | VRAM before / after |
|---|---|---|
| Fan open | 203 / 183 | 155 / 83 |
| Fan closed | 182 / 167 | 100 / 68 |
| Grid 50 open | 256 / 228 | 190 / 121 |
| Grid 50 closed | 225 / 202 | 140 / 112 |
| Grid repeat closed | 237 / 229 | 143 / 118 |

The 2026-09-24 review's guard estimates double-counted DRM file descriptors;
these figures replace them.

Validation: 158 frontend tests and production build, 21 backend tests (two
opt-in skips), both hosted Wayland regressions, `InteractionTest.qml` offscreen,
and four native CTest suites pass. Rust is unchanged. Limits: normal-session
pointer acceptance is the user's; multi-output remains unverified; whether a
click dismisses depends on whether its target takes keyboard focus.

### Dock stays live over an open stack — 2026-09-25

Follow-up nits after `1a1109e`, requested by the user, who verified them live and
accepted them for commit (2026-09-25).

- The folder tile and its close arrow cross-fade over 180 ms. Folder tiles keep
  both rasters mounted. The opacity-only transition is specific enough to survive
  the magnifying and rest rules that set `transition: none` on `.ico`, since a
  click almost always lands mid-magnification. The faded-out raster leaves
  painting once its fade ends.
- Zoom and tooltips stay active while a stack is open. The helper reports the
  horizontal span it occupies in the tooltip band with `opened` and `shown`,
  relative to its anchor. Grid reports its panel. Fan reports its bottom row
  (pill and icon), or its whole panel until items arrive; higher rows clear the
  band. The host converts the span to screen-centre coordinates and publishes it
  as `zone`. The dock hides only tooltips overlapping it, with 8 px clearance.
- Regression from `1a1109e`, fixed: clicking an app group with two or more
  windows while a stack showed did nothing, because popups stayed blocked. A
  click or hover dwell that opens the popup now closes the stack first: one
  popup at a time, as a menu and this popup already dismiss each other. The
  host gates popups on the stack still showing.

Evidence in `build/stacks-guard-review/`. `tooltips.py` runs an isolated dock with
six folder pins, the last one Grid. Opacity samples ramp 0 to 1 in about 180 ms
in both directions while the row is magnified. With a Fan on the first pin, its
own tooltip and its neighbour's are hidden and the rest show. The Grid hides the
three tiles under its panel and shows the far one. Tooltips return on close.
`popup.py hover|click` injects two windows. A hover dwell or a click on the
group sends the close, then the popup request, and the host starts the popup
helper (it reports unavailable in the isolated session, which has no window
capture). Dwelling on the open folder itself keeps the stack. The hosted Wayland regression
now asserts both zone shapes.

Validation: 165 Rust tests, 159 frontend tests and production build, 21 backend
tests (two opt-in skips), both hosted Wayland regressions and
`InteractionTest.qml` offscreen pass. `NativeMenuTest.qml` was not rerun: it needs
the pointer parked and the session was in use; no menu path changed.

### Pre-packaging hardening: code cleanup — 2026-09-25

Item 4 and its follow-up are committed as `1a1109e` and `354d97c`. Item 5 is a
cleanup; behavior is unchanged except for invalid stored limits.

- `src/stacks.rs` retires the helper through one `reap(child)`, shared by drop
  and shutdown: close stdin, wait on a thread, never kill, so accepted file jobs,
  clipboard and drags finish.
- `src/pins.rs` builds `folder_pin()` directly rather than mutating a separator.
- `src/stack_settings.rs` explains its lenient `Deserialize`: the settings live in
  the pins file, so one unknown value must not reject the store. An invalid
  stored limit (0, above 50, negative, non-integer) now falls back to the view's
  default instead of clamping to 1 or 50, superseding the clamp described under
  the per-folder section. Menu changes are still rejected outside 1–50.
- `stacks/native/hostchannel.cpp` notes that one `HostChannel` exists per
  process, since its constructor ignores SIGPIPE process-wide.

Validation: 165 Rust tests (145 host, 10 plate, 10 tooltip), including new
fallback cases, the debug build, the native rebuild and four CTest suites pass.
No live run: helper spawning and teardown paths are otherwise unchanged. The
helper's stderr stays in the dock journal for now, by the user's decision.

### Fan rows follow the curve — 2026-09-25

User nit: the top rows turned in place instead of following the curve. Row
rotation was a fixed linear tilt (14° at the top) unrelated to the curve, whose
top tangent is 11.6° for nine rows and flattens as rows are added (8.5° for 12,
4.1° for 24). `FanLayout.angle` now returns the tangent of the `offset` curve,
so each row's horizontal axis is normal to it. That fix alone left positions,
the curve, motion and window sizing unchanged; mid-motion rows still scale their
resting angle by their pose. A stronger fan now means a larger `bend`, which
turns the rows with it. The user then set `bend` to 75 (top tangent 13.5° for
nine rows, 9.9° for 12). At the old fixed 110 px right inset, a nine-row Fan
topped by a thumbnail pushed its tilted corner past the window edge, which the
clipping test caught. The inset is now `bend + 46`, and the Fan window grows
with the curve (`windowWidth = 420 + bend - 64`, 431 px), keeping the label
room and edge clearance of the accepted layout. The thumbnail shadow's faint
tail reaches the edge at alpha 5/255, the same as before the change.

Validation: the Fan layout test (5 cases, including a new numeric-tangent check
that fails on the old tilt) and `InteractionTest.qml` offscreen pass. Content
captures of a disposable 14-image folder at limit 11 on eDP-1, before and after:
`build/stacks-fan-curve-review/compare.png`; bend 75 with 12 and nine rows
in `bend75-final.png`. The clipping test now includes the real window width.
The hosted Wayland regression passes. The user accepted the rotation fix and
bend 75 (2026-09-25). A bend slider joins the deferred Fan settings; any
remaining edge cases of other bends get covered with it.

### Packaging the stacks runtime — 2026-09-25

Codex implemented most of this and stopped at its usage limit; the work was then
reviewed and finished. [Layout, dependencies and development setup](stacks-packaging.md).

- The pacman package builds and installs a private runtime under
  `/usr/lib/surfboard/stacks`: Quickshell v0.3.1 from a pinned, checksummed
  source archive with the accepted minimal features, the native module, the
  launcher, the folder adapter and production QML (test files excluded). The dock
  resolves the launcher from its own executable's prefix (`src/paths.rs`), not
  the checkout it was compiled in. `stacks/runtime.py` selects one complete
  runtime, the checkout's build directories or the installed files, with no
  system-Quickshell fallback.
- Qt updates, by the user's decision: codex pinned exact `qt6-*` versions, which
  would block `pacman -Syu` on every Qt release. The dependencies are unversioned
  instead. `qt-versions.json` records the build Qt, and the launcher refuses a
  different installed Qt. `launch.py --host` sends that reason as a `failed`
  event, and `src/stacks.rs` shows it as the dock notice instead of the generic
  startup failure. The dock itself keeps working.
- A hidden `surfboard-stacks.desktop` registers the app ID the launcher passes
  to Quickshell (`QS_APP_ID`), for portal registration.

Validation: `makepkg -fcd` from a clean `$srcdir` and its `check()`: 167 Rust,
159 frontend, 29 Python (two opt-in skips), five Fan layout tests and four
CTest suites pass. `build/stacks-package-review/check.py` extracts the package
into a bwrap namespace with the checkout hidden. There `launch.py --check`
resolves only `/usr/lib/surfboard/stacks` paths, the hosted lifecycle test passes
against the staged launcher, and the Fan and Grid content captures (`fan.png`,
`grid.png`) show an image preview and a video filmstrip. The staged dock opens
and closes Fan, Grid and Fan again through its folder buttons. The first run
failed once: the live session took keyboard focus from the test Fan, which
dismissed before `shown`; the rerun passed. `qt-guard.py` runs the debug dock
against the package runtime with a mismatched record. Its notice reads "Folder
stacks need a rebuild: surfboard was built with Qt 6.0.0, and Qt 6.11.1 is now
installed." (rendered 420×32 px); with a matching record, the next click opens
the stack with no second error.

The user installed `surfboard 0.1.0-2` and verified it in their session
(2026-09-25): "Works flawlessly." Limits: the portal app-ID registration could not
be observed staged, because the session portal reads the real
`/usr/share/applications`; whether the installed desktop ID silences the portal
warning was not separately checked. No clean-chroot build. These builds used `-d` with CLI11
from an extracted package; the user's `--nodeps` build (their `bun` is not a
pacman package) then failed until the `cli11` makedepend is installed, which
the packaging doc now states. Multiple outputs remain unverified.

### Quickshell from pacman — 2026-09-25

The private Quickshell build got stacks started; with a usable v1, the user
asked for dependencies managed by pacman. Committed first as the checkpoint
`f6c1fcf` (bundled runtime, installed and user-verified).

The recorded reason for the private build, "the distro binary has a private Qt
ABI mismatch", turned out to be a partial upgrade. Arch's `quickshell 0.3.1-1`
(built 2026-08-21) fails to load here with `undefined symbol:
QUntypedPropertyBinding(QPropertyBindingPrivate*), version Qt_6`, because it was
built for Qt 6.11.2 while this machine still has 6.11.1. The last full
`pacman -Syu` was 2026-06-20, with 1005 packages pending. On a current system
Arch rebuilds Quickshell whenever Qt changes.

- `pkgrel=3` depends on `quickshell>=0.3.0` and drops the bundled source,
  its build script, its licenses and the dependencies only it needed (`cli11`,
  `jemalloc`, `libdrm`). The native module and `qt-versions.json` guard stay:
  the module still uses private Qt APIs.
- `stacks/runtime.py` runs the `quickshell` found on `PATH` for both checkout and
  installed layouts, or the `SURFBOARD_QUICKSHELL` command or path. A missing
  Quickshell fails with "install the quickshell package". The hosted keyboard
  test resolves Quickshell the same way.

The user is not upgrading the system yet (custom Plasma 6.7 forks). No Arch
build of 0.3.1 exists for Qt 6.11.1, but the archived `quickshell 0.3.0-2`
(built 2026-06-05, between Qt 6.11.1 on 13 May and 6.11.2 on 18 Aug) is. Run
from a scratch extraction before installing, it opened Fan and Grid with image
and video previews, and the hosted Wayland tests and `InteractionTest.qml`
passed. The user installed it with `pacman -U --asdeps` from the Arch archive,
adding only `cpptrace` and `libdwarf` and upgrading nothing. The dependency is
therefore `quickshell>=0.3.0`; the next full `pacman -Syu` upgrades Qt and
Quickshell together, and the rebuild notice then covers the native module.

Validation: `makepkg -f -c --nodeps` (the user's command) builds `0.1.0-3`, and
its `check()` passes (167 Rust, 159 frontend, 29 Python with two opt-in skips,
five Fan layout tests, four CTest suites). The staged `check.py`, now hiding the
whole checkout, resolves `/usr/bin/quickshell` with every other path under
`/usr/lib/surfboard/stacks`. The hosted lifecycle passes, the Fan and Grid
captures show an image preview and a video filmstrip, and the staged dock opens
and closes Fan, Grid and Fan again. From the checkout, `stacks-run.sh --check`
resolves the system Quickshell and both hosted Wayland tests pass. `qt-guard.py`
was not rerun: the guard and notice code are unchanged since their check. The
user installed `0.1.0-3` and verified it in their session (2026-09-25). The
installed dock runs the packaged stacks, so checkout edits under `stacks/` show
only after a package rebuild or in a development dock.

### Thumbnail shadows: blur-shape publisher restored — 2026-09-26

User report: after packaging, the thumbnail shadow ring showed blur that no
pre-packaging session had. Packaging was not the cause. Better Blur DX keeps
D-Bus-published shapes in KWin's memory until KWin restarts, and in silhouette
mode any texel above alpha 0.02 gets full blur, so an in-surface soft shadow
blurs its backdrop out to a hard contour. During the boot of 22–25 Sep an
`alpha-threshold` shape for `quickshell` was live; that boot's 23 Sep compositor
capture (`build/video-preview-review/fan-compositor.png`) shows the backdrop
sharp up to the thumbnails. The reboot at 16:34 on 25 Sep dropped it, just
before the first packaged install. Every runtime (bundled 0.3.1, system 0.3.0,
the pre-packaging launcher) shows the halo without the shape and loses it with
the shape.

The parked `BlurShape` publisher from `e639367` is restored unchanged
(`stacks/native/blurshape.*`, hooked in `shell.qml`): it publishes kind
`alpha-threshold` at the pill fill alpha once the effect advertises that
capability with alpha masking on, retries with backoff while the effect is
unreachable, and republishes on `surfaceShapesReset` and on a new KWin owner.
Blur under a shadow now fades with the shadow's alpha instead of stopping at a
hard edge, as it did before the reboot, and it survives restarts. Its test adds
a handshake against a fake effect on a private D-Bus name.

Validation: native CTest 5/5 (blurshape 6/6 cases) and both hosted Wayland
tests pass. In a headless KWin running the backed-up effect the user reinstalls
(1.5 scale, copied `kwinrc`, fixed checker backdrop), master's runtime publishes
nothing and shows the hard halo, while this runtime publishes
`alpha-threshold 0.319997` and shows the faded look. Evidence:
`build/stacks-blur-shadow-review/publisher-run/`. The user reinstalled the
backed-up effect with `0.1.0-5` and verified it (2026-09-26). A fully blur-free shadow
through a new effect flag is parked on `parked/no-blur-shadow-2026-09-26` in
both repositories.

### Stack fixes after the Grid revamp — 2026-09-27

User reports, each reproduced in the headless KWin before the fix:

- **Closing while scrolled.** Cells gathered at `bodyHeight` in content
  coordinates, so a scrolled Grid collapsed them towards a point raised by
  `contentY`, into the header's blur strip and out of the clipped body. They
  now gather at the pointer on the visible body's bottom edge wherever it is
  scrolled (the search field was not involved).
- **Abandoned drags.** Every drag closed the stack. `FileActions.dragFinished`
  now says whether a target accepted the drop: a drop closes the stack, a
  cancelled drag (Escape, released over the stack or anywhere nothing takes
  it) leaves it open. Wayland tells a drag source only that, not where the
  pointer was released. A close asked for during the drag still happens once
  it ends.
- **Missing folders.** A pinned folder that cannot be listed still opens and
  says why. The Grid shows the user's `exclamationmark.triangle` glyph,
  "Unavailable" at the folder name's weight and the reason, centred in the
  whole one-row Grid (header included) in MacWhiteLabel's subdued vibrancy;
  Fan shows the reason in its pill. `folder.py` words the reasons ("This
  folder was moved or deleted.", "This folder's drive or network share isn't
  connected." under `/run/media`, `/media`, `/mnt` or a GVFS share, no
  permission, not a folder). The pin stays: the user removes it. (Unpinning a
  deleted or moved folder on click, but not one on a mount location, shipped
  in pkgrel 21 and was dropped once both views explained themselves.) The
  Grid's spinner no longer spins for a folder that failed, and its folder
  button no longer opens the previous folder.
- **Crashes.** Missing folders did not crash the helper in the rig (Fan, Grid,
  reopening, a folder vanishing while open, host exit). The user's two
  quickshell core dumps that day had other causes. At 03:39 a package upgrade
  replaced the QML under the running helper: quickshell reloaded it and
  crashed in its file watcher. `QuickshellSettings.watchFiles = false` does
  not stop that reload in quickshell 0.3.0; `Quickshell.watchFiles = false`
  does (the rig replaced files as pacman does: two reloads before, none
  after). At 01:44 a forked copy of the helper (its parent was the helper; it
  did not exec) ran quickshell's teardown and crashed destroying the
  alpha-modifier global. What forked it is not known. `SurfaceFade` now makes
  protocol requests only from the process that created its objects and while
  that connection has no error, so a forked copy can no longer write to the
  helper's Wayland socket.
- **Fan names elided early.** Tilted rows draw their name at 2x, which hints
  up to 0.05 px wider than the 1x measure the pill was sized from; a width
  landing exactly on the pixel grid then elided ("packaging", "patches"). The
  pill now fits the wider of the two.

**Device pixel ratio (follow-up, pkgrel 23).** Inside a stack window
`Screen.devicePixelRatio` is the output's rounded-up integer scale (2 on the
user's 1.5 output) while the window renders at 1.5 (a 100 x 50 item grabs
150 x 75), so every "snap to the device grid" in the stack QML rounded to half
pixels. Grid thumbnails, their highlight and frame sat at 40.5 device px in
their cells (a half-covered edge column, now a single step), Fan's flat row
and pill sizes missed the grid, its tilted rows rendered their layers at
2.67x device where the comments intend 2x, and previews decoded at 200 px for
150 px squares. The Grid, its scroll body and edges, Fan rows, pills and
thumbnails now take `Window.window.devicePixelRatio` (Qt 6.11's effective
ratio, with a change signal), falling back to the screen's only outside a
window. InteractionTest checks, in the 1.5 rig, that the Grid uses the
window's ratio and that thumbnail boxes and a pill land on whole device
pixels (the old ratio fails it). Fan measured within about 1% of its old edge
energy; whether tilted thin lines bead less at an exact 2:1 is the user's to
judge live.

Validation: Python 32 (reasons, mount locations), CTest 6/6 (a cancelled
drag reports no drop), InteractionTest in both variants (scrolled cells
collapse to the pointer; the Unavailable state shows its reason centred and
clears with it), both hosted tests
(`ShellKeyboardTest`: a missing folder opens the Grid's Unavailable state, a
cancelled drag keeps the stack open, a drop closes it). Rig films and captures:
the scrolled close before and after, the Unavailable Grid and Fan, a Fan label
probe (3 of 23 short names truncated before, none after). Real drag-and-drop
and focus after a cancelled drag need a live check (the headless KWin has no
input devices); the user verified every fix live on pkgrel 21.

### Multiple outputs and hot-unplug — 2026-09-28

No real second monitor was available. The headless KWin rig ran two virtual
outputs (`--output-count 2`) at mixed scales, 1.5 beside 1 or 1.25, and a 960 x
600 logical output (scale 3) for small-screen layout; `kscreen-doctor ...
disable` stood in for an unplug. The client sees both the same way (the
`wl_output` goes away), though a real unplug's timing may differ. Rig-only
drivers ran the real helper through its host protocol. The code for output
transfer and removal (`shell.qml`'s transfer after the old surface's final
commit, `onScreensChanged`) was already in place and needed no change.

- A stack opens on the output the dock names, at its x, on either output. An
  open on the other output closes the stack first and reopens it there.
- Unplugging the stack's output while it is shown, opening or closing closes
  it once (the host's tile reverts on `closed`); the helper stays resident
  and opens on the remaining output. An open naming the missing output gets
  `unavailable`; once the output returns, it opens there again.
- Unplugging the other output leaves an open stack alone.
- A stack moved between outputs of different scales (1.5 and 1.25, both
  views) renders pixel-identical to a fresh opening on that output.
- On the 960 x 600 output the Grid narrows to 944 px (five columns) and
  scrolls, with its arrow stopping just inside the corner at either edge; Fan
  fits four rows.
- Fan near a screen edge shifts off its tile (see Current state): accepted for
  now by the user.
- The helper logged no warnings and exited cleanly after every run.

Validation: `test_hosted.py` gains `test_outputs_transfer_and_unplug`, opt-in
with `STACKS_TEST_UNPLUG_OUTPUT` (it disables and re-enables that output with
`kscreen-doctor`, so only in a disposable compositor): transfer both ways,
unplug while shown, opening and closing (one `closed` each), `unavailable` on
the missing output, reopening after it returns, and the other output going
away. The helper harness moved into a shared `Helper` class for both hosted
tests. In the rig with two outputs all three hosted tests pass; with one
output the new test skips and the others pass. With `onScreensChanged`
disabled the new test fails ("No closed/3"). Python 33 (three opt-in skips).
Rig drivers and captures: `multi-drive.py`, `multi-dpr.py`, `multi-small.py`,
`session-hosted-multi.sh`, runs `grid-rig/mo-*`.

### Opening latency — 2026-09-29

The user noticed a delay before the Grid opens and a smaller one for the Fan.
Profiled in the headless rig on Downloads (9,480 visible entries, read-only)
with a resident helper driven through its host protocol and a probed copy of
`stacks/ui` logging timestamps. Medians of 10 to 20 warm openings per case:

| Open to first frame | Fan, 8 | Grid, 8 | Grid, 50 |
|---|---|---|---|
| ms | 139 | 139 | 203 |

The Grid view costs nothing by itself; the number of items does. Where the
time goes:

- **The folder adapter, about 80 ms, in both views.** Every opening starts
  `folder.py`, and the window maps only once its selection arrives:
  interpreter 14 ms, `argparse` and the `_colorize` module it imports on
  Python 3.14 about 13 ms, `urllib.request` (imported by the first
  `Path.as_uri()` on Python 3.14) about 24 ms, and the scan itself (`scandir`
  and `stat` of every entry) about 20 ms. Previews follow the selection in the
  same process and never delay the window.
- **The window is rebuilt at every opening.** Quickshell 0.3.0's layer-shell
  `PanelWindow` returns `deleteOnInvisible() = true` (its comment: a Qt
  protocol error when geometry and visibility change in one frame), so hiding
  deletes the `QQuickWindow` and showing builds a new one. Every opening
  reattaches every item, rebuilds its scene-graph nodes, uploads its textures
  again and compiles shader pipelines again (Mesa's compiler threads used about
  65 ms of CPU per opening). This part scales with items: setting
  `panel.visible` took 50 ms for 50 items and 10 ms for 8, and the first
  frame's sync 25 ms. Keeping the surface mapped while invisible would avoid
  it but reopens the blur and focus teardown work, so it stays.
- **The Grid's previews decoded twice per opening.** Their decode size
  followed the window's own ratio, and a new window starts at the integer
  scale (2) before the fractional one (1.5) arrives, so all previews decoded
  again on every opening; closing, with no window, decoded them once more at
  `Screen.devicePixelRatio`. Each decode showed the file's icon, then faded the
  preview in over 220 ms, so the Grid appeared before its content. The Fan
  decodes at a fixed 192 px and never did this.
- **First opening after the dock starts:** the helper is spawned then, 250 to
  410 ms before it is ready.

Fixed: the dock sends the output's fractional scale (its own surface's) with
each opening (`scale`), and the Grid decodes previews at that scale
(`GridView.previewScale`); pixel snapping still follows the window. A/B in one
build, the same code opened with and without `scale`, 15 warm Grid-50 openings
per helper, two helpers each: decodes per opening 40 → 0 and per close 40 → 0.
Only rows that the Fan had rebuilt decode, once instead of twice. With no
decode, a preview stays framed from the first frame. First-frame times in
that run were too noisy to compare (the machine was busier; the adapter's
median was 128 ms against 80 before), so no gain there is claimed. Standalone
launches send no scale and follow the window as before. The user verified it
live on package release 38.

The helper now runs only while a folder is pinned. Once the startup
choreography is over, the dock starts it if any folder is pinned, starts it
when the first folder is pinned (from the dock, a drop, `surfboard --pin` or
an import: every pin change reaches the page through `setPins`), and stops it
when the last folder pin goes, by closing its stdin, so an open stack closes
and a drag or file job finishes first. A crashed helper still restarts on the
next opening. It costs about 145 MiB RSS idle, 265 MiB after a few openings,
much of it shared libraries. In the rig, isolated docks with disposable pins
(`grid-rig/prewarm-dock.py`, run `pw-2`): the first click reached the helper
in 3 to 6 ms, against 251 to 285 ms when the page's request was dropped (the
old behaviour); removing one of two folder pins kept the helper, removing the
last stopped it, and `surfboard --pin` on a folder started it again; a dock
with no folder pins never started it. The user verified it live on package
release 39.

Since release 108 the dock also recycles a helper that has shown a stack:
ten seconds after the stack closes, without a reopen, the helper is retired
the same way and a fresh one prewarmed, because a used helper kept about
150 MiB more than a fresh one (measured; `docs/qml-dock-port.md`, "Memory
follow-up"). Since release 109, when the last opening was a Grid, the dock
sends the fresh helper that opening as `warm`: it prepares the folder's
selection, delegates and previews without showing anything, so the next
Grid opens as quickly as a warm reopen, for about 60 MiB.

**The folder adapter is Rust now** (`stacks/folder/`, binary
`surfboard-stack-folder`, a workspace member built with the dock and
installed beside the other helpers). It replaces `folder.py`, `previews.py`
and `video_previews.py` and speaks the same protocol, so the QML side only
runs it directly instead of through `python3`. The host passes its sibling
binary to the helper (`SURFBOARD_STACK_BACKEND`); `runtime.py` falls back to
the package's, or a checkout's `target/debug` then `target/release`.

- Same output. It keeps Python's behaviour where anything depends on it:
  pathlib's path text, `Path.as_uri()` escaping, `json.dumps` strings
  (surrogate escapes for names that are not UTF-8), `str.casefold()` for the
  filter, `mimetypes` (its built-in table, generated into
  `mime_defaults.rs`, overridden by `/etc/mime.types` as Python does), and the
  preview cache's file names (sha256 of the same JSON), so an existing cache
  stays valid. Against the Python adapter on Downloads: the selection message
  was identical (all but its timing) for seven limit/query/hidden cases; type,
  icon and URI agreed for 1,712 files across the 80 most common extensions;
  with two copies of the user's cache both found the same 40 previews in the
  same files and generated none.
- Previews. JPEG decodes through the system libjpeg-turbo at Pillow's draft
  scale (the largest DCT scale that keeps both sides at 256 or more), other
  formats through the `image` crate (AVIF through the system dav1d) and ICNS
  through the `icns` crate, recognised by content; then Pillow's thumbnail
  size, its integer box reduce and bicubic resize on premultiplied alpha,
  EXIF orientation last. On sampled Downloads files (all 145 AVIF, 90 ICNS,
  428 WebP, 135 GIF; 250 each of JPG, JPEG and PNG) it decoded everything
  Pillow did and two ICNS files Pillow did not; HEIC stays an icon in both.
  (Corrected by the [adapter review](stacks-adapter-review.md): that was a
  decoder test. Through the adapter ICNS files had no image type and never
  reached a decoder, and on synthetic samples TGA, ICO with RGB PNG images,
  JP2, PCX, SGI, XBM and AVIF rotation differed from Pillow.)
  Fresh previews of the 40 newest previewable files: same files, same sizes,
  median pixel difference 0.12 of 255. The largest (6 of 255) is a GIF, which
  Pillow resizes with nearest neighbour (palette images) and Rust filters.
  Video frames come from the same `ffprobe`/`ffmpeg` commands; each child
  gets `PR_SET_PDEATHSIG`, so a cancelled run (SIGTERM) removes its temporary
  files and leaves no extractor behind.
- Parallel. Up to four workers make previews, photos first, reported as each
  is ready; the 20 s video budget and 4 s per-video timeout are unchanged.
  Decodes above 8 megapixels run one at a time to bound memory (only the
  decode did; the review found 652 MB peaks and fixed it). Fresh
  generation of those 40 previews took 1.3 s against Python's 4.6 s; a run
  with 40 cache hits took 23 ms against 140 ms. No GPU: the heavy part of a
  preview is entropy decoding, which is serial CPU work, JPEGs already decode
  at an eighth of their size, and a GPU context per short-lived process would
  cost more than the work.
- Opening latency, A/B in one build in the rig (same probes, alternating
  helpers, 24 warm openings each): adapter start to selection 94.5 → 26 ms
  (Grid) and 86.5 → 21 ms (Fan); open to first frame 242 → 156 ms for a
  50-item Grid and 146 → 77 ms for the Fan.
- Tests: the Python tests are ported (34 unit and 4 process tests, including
  a real FFmpeg frame with display rotation and a cancel during extraction);
  `cargo test` runs them. Dev builds optimise the adapter and its decoders
  (`[profile.dev.package]`), which were five times slower unoptimised.
- Packaging: `python-pillow` is no longer needed; `dav1d` and
  `libjpeg-turbo` are listed. Python itself stays for `launch.py` until the
  launcher moves into the host (next step).
- The user verified it live on package release 40 ("the speed boost is
  immediately noticeable").

**The launcher is Rust too** (`src/stack_runtime.rs`): the dock resolves the
runtime (the same rules and messages as `runtime.py`: one complete set from the
running binary, required files, executability, the Qt record) and starts
Quickshell directly with `launch.py`'s environment, so no Python runs between
the dock and a stack. `surfboard --stacks` replaces `launch.py` for tools and
tests with the same options (`--check`, `--host`, standalone `--folder`...);
`scripts/stacks-run.sh`, `test_hosted.py` and the rig use it. `launch.py`,
`runtime.py` and their tests are gone (the runtime tests are ported), and the
package no longer depends on Python; `test_hosted.py` stays a dev-only Python
harness for the rig. `SURFBOARD_STACK_TEST_LAUNCHER` is gone:
`SURFBOARD_QUICKSHELL` and `SURFBOARD_STACK_BACKEND` substitute parts, and
`STACKS_TEST_SURFBOARD` picks the binary the hosted tests run. In the rig the
real dock started the helper after its startup, kept it with one of two folder
pins, stopped it with none and restarted it on a re-pin; the hosted tests
pass. A cold helper start (first click without prewarm) measured 196 to 317 ms
against 251 to 285 ms through Python, within the noise: Quickshell's own
startup dominates, and prewarm hides it anyway. Package release 41 pointed
the hidden `surfboard-stacks.desktop` at `/usr/bin/surfboard --stacks`, which
cost the dock its window-management grant (KWin reads grants from the first
application entry on an executable; [details](stacks-packaging.md)); release 42
sets its `Exec` to `true` and a test keeps packaged entries on distinct
executables. The user verified it live on package release 42.

Rig tools: `openprof/` and `grid-rig/session-openprof.sh` (runs
`grid-rig/op-*`, `op-rust1` for the A/B).

**Review of both steps** (same day): [stacks-adapter-review.md](stacks-adapter-review.md)
lists the findings, the fixes and their measurements: a decoder hang no
longer holds an opening (a watchdog gives up and marks the file), SIGTERM ends
a scan at once, large images take turns from decode to reduce (8 × 36 MP
PNGs: 141 MB peak instead of 652 MB), AVIF size and rotation come from the
container, cached previews are checked chunk by chunk, truncated JPEGs keep
their icon, ICNS files get previews, TGA and QOI none. The user verified the fixes live on package
release 43. Since 2026-09-30 files the adapter cannot decode (HEIC, PDF, SVG,
fonts) show the thumbnails Dolphin made, read-only, and the preview cache is
private (same file).

### Fan rows built once per opening — 2026-11-08

Package release 126, rig-verified. The Fan's rows are a Repeater over a
count, which rebuilds every row whenever the count changes, and a selection
arrives one `append` at a time with `matches` (the overflow row) set first.
A helper not yet shown counts as visible, so its first opening built
1 + 2 + … + 9 = 45 rows for nine; helpers are replaced 10 s after each use,
so most openings were a first one. The rows now wait for the whole
selection (`source.selected`). Rig, two openings of Downloads on a fresh
helper: 54 rows built, the first opening's over 31 ms (`rows-before1`),
against 9 per opening in one 13 ms pass (`rows-after1`); hosted tests pass.

### Alt+F4 on an open stack — 2026-11-08

Package release 124, rig-verified (`drive.py` step `altf4`). KWin's close
(Alt+F4) on the focused stack window sends the layer surface `closed` and
waits for the client; Quickshell then closed the window behind the shell's
back. The host never heard a close: the folder tile kept its close arrow
and a dodged dock stayed revealed; clicking the tile closed the orphan
through the hidden-window path, which left `progress` at 1, so the next
opening (Fan or Grid) appeared without its animation. Now the shell
refuses that window close and closes as Escape does, animated (rig: 15
frames over 0.29 s, as a normal close; the next opening animates, 22 frames
over 0.35 s). A window that goes anyway without a close from the shell
(`surfaceClosed`) settles as a finished close (reported closing and
closed, `progress` 0), as does any close of an already hidden window.
Rig, Fan and Grid; the fallback with the refusal disabled; the hosted tests
on one and two outputs.

### Fan labels over light backdrops, the empty Fan — 2026-11-07

Package release 123, rig-verified: the Fan's filename pills, its overflow
glyph and its message turn their text black over light backdrops, as the
dock tooltip's, from Better Blur DX point probes on the stack window's own
`quickshell@utility` key; an empty or unavailable Fan shows its message as
a dock tooltip over the folder tile instead of in a row-sized window.
Details, measurements and limits: [adaptive-dots.md](adaptive-dots.md),
"Fan labels".

### Fan pill styling — 2026-09-22

User direction: Fan labels are the dock icon tooltip with arrow height zero,
shared through reusable components. Implemented from the helper's real renderer,
not from a screenshot.

- `stacks/native/tooltippaint.{h,cpp}` is a line-for-line C++/cairo port of
  `src/bin/surfboard-tooltip.rs` (`TooltipShape`, `ArrowCurve`, path/body
  construction, Dual outline) and `src/bin/surfboard_tooltip/paint.rs` (glass
  plus-lighter light bands with zeroed light-map alpha, plus-darker outer
  ring). Same library, same operators, same clamps and defaults, so the pixels
  match the helper. Any tuning change to the helper must be mirrored here.
- `TooltipSurface` (`stacks/native/tooltipsurface.{h,cpp}`) exposes that painter
  to QML with the helper's property vocabulary and renders at the window's
  device pixel ratio into a premultiplied texture (no unpremultiply, so light
  added to RGB with untouched alpha survives to the compositor blend).
  `arrowHeight` defaults to zero: the pill.
- `stacks/ui/surfaces/TooltipStyle.qml` (singleton) holds the user's live
  `surfaces.tooltip` settings, passed as JSON in `SURFBOARD_STACK_TOOLTIP` by
  `stacks/launch.py` from `~/.config/surfboard/config.json` (read-only; the host
  passes the same JSON later). Fallbacks mirror `config.rs` defaults; Glass uses
  `glass_radius` like `effective_radius()`. Label typography is the helper's
  `.tooltip-label` CSS: `system-ui` 14px, weight 550, `opsz` 19, white at 0.85.
  Both Pango and Qt resolve `system-ui` to Adwaita Sans (wght 550) here.
- `TooltipBubble.qml` binds a surface to the style (plus an optional hover
  lift of +0.16 HSL lightness, a stack-only addition since the tooltip has no
  hover state; user-chosen over an alpha lift);
  `TooltipLabel.qml` adds the text with the helper's padding and end elision.
  `FileLabel.qml` is removed; Fan labels, the overflow circle and the shell's
  status messages use these. Grid still draws its plate with `GlassSurface`;
  migrating it to `TooltipSurface` with the style's arrow height retires
  `Geometry.js` in the Grid polish slice.
- Fan labels elide in the middle to keep extensions visible (the tooltip
  elides at the end). Labels render through a smooth layer: native-hinted
  glyphs alias under the row tilt, a resampled pill does not (compared on
  `build/fan-pill-rotated-native.png` vs `build/fan-pill-rotated-layer.png`).
- Layout restored from the parked pass: `stacks/ui/FanLayout.js` (curve, tilt,
  stagger, capacity, window height from actual rows), `stacks/fan-layout.test.cjs`,
  300ms open / 220ms close, `OpenFolderGlyph` on the overflow circle, icon hover
  highlight moved to the label. The overflow circle keeps a circular corner
  handle; the tooltip's squircle handle at radius = half width bulges.

Evidence: native build; CTest 3/3 (`tooltipsurface` pins inset/ring coverage,
fill alpha under the light bands using cairo's 16-bit colour rounding, the
arrow variant and 1.5× rendering); `node --test stacks/fan-layout.test.cjs`
4/4; `InteractionTest.qml` offscreen PASS; live Fan runs with the three-file
fixture and Downloads (read-only) exited through the terminal frame with
content captures `build/fan-pill-fixture.png` and
`build/fan-pill-downloads-layer.png` at 1.5 scale (transparent background, no
compositor blur). Pills show the glass capsule, top/bottom rim light, darker
side ring and Adwaita Sans 550. Not yet done: the user's side-by-side visual
acceptance against a real dock tooltip on the same backdrop, and hover-lift
tuning. Observed, not investigated: a directory entry in Downloads rendered a
blank icon square in `StackItem` (pre-existing icon path, unchanged here).

```sh
ctest --test-dir build/stacks-native --output-on-failure
node --test stacks/fan-layout.test.cjs
bash scripts/stacks-run.sh --folder ~/Downloads --view fan --timeout 4000 --capture "$PWD/build/fan.png"
```

### Fan polish nits — 2026-09-22

Baseline for the pill styling is `c73dad2` (user accepted). This pass, kept
uncommitted for the user's check:

- **Tilted pills and text**: labels render through a supersampled (2× device
  pixels), mipmapped layer, and `TooltipSurface.supersample: 2` paints the
  bubble at the same scale so the layer captures it 1:1. Native-hinted glyphs
  stay for the unrotated row; rotated rows resample from the 2× texture.
  Crop: `build/fan-nits-rotated.png`.
- **Thumbnail edges and frame**: previews are masked to a rounded rect
  (`MultiEffect` mask, 1px inside a white 30% hairline, radius 5) and the
  icon/preview/frame group goes through the same supersampled layer in Fan
  (`StackItem.supersample`). Theme icons keep the direct path with
  `Image.antialiasing`. The hairline shows the compositor blur because the
  whole stack surface is blurred. No shadow: a soft shadow would enter the
  alpha-blurred buffer; the "old macOS photo frame" and "plain rounded
  rectangle with shadow" options both need a separately proven shadow path.
  Crop: `build/fan-nits2-thumb.png`.
- **Hover glow**: `TooltipBubble` fades its fill over 160ms (`hoverFadeMs`);
  the lift is +0.16 HSL lightness at the tooltip's alpha. Not yet checked live
  with a pointer.
- **Mime icons**: `MimeIcons` (native singleton, `QMimeDatabase` extension
  match, `QIcon::hasThemeIcon`) picks the type icon, then its generic icon,
  then a document fallback; the adapter's coarse name remains the last resort.
  Breeze has no `application-x-generic`, which is why archives showed a text
  icon. Verified with a disposable fixture (`build/stack-icon-fixture`: folder,
  zip, pdf, mp4, flac, txt, xlsx) in `build/fan-icons.png`; the pdf icon is
  whatever the active theme maps `application-pdf` to.
- **Outside-click guard**: unchanged; see the discussion recorded in the roadmap
  note below. Wayland offers clients no passive observation of pointer input,
  so a click can only be seen by the surface that consumes it.

Evidence: native build, CTest 4/4 (new `mimeicons` test), interaction test
PASS, live Fan runs on the icon fixture and Downloads (read-only) exiting
through the terminal frame. Visual acceptance of the frame and fade is the
user's.

### Fan sharpness pass — 2026-09-22

Nit pass `5e1918d` accepted by the user with follow-ups: pills and text still
soft, thumbnails soft, hairline a little thicker, fade previews in.

- **Cause of the softness**: every row went through the 2× layer. Qt
  rasterizes text at the window's 1.5× regardless of the layer, so glyphs were
  upscaled 2× then box-filtered back; mipmap sampling added a second box
  filter; and layer quads at odd logical coordinates sit on half device pixels
  at 1.5× scale.
- **Untilted row**: no layer, `supersample: 1`, item position snapped to the
  device grid (`FanView` `snap`), and `TooltipLabel` rounds its size to the grid,
  so the cairo texture maps 1:1 like the tooltip helper. Crop:
  `build/fan-crisp-row0.png`.
- **Tilted rows**: the label's `Text` is rasterized at 2× (`font.pixelSize × 2`,
  `scale: 0.5`) so the 2× layer holds real 2× glyphs. Pill size is measured by
  a hidden 1× probe so every row's pill height matches. Crop:
  `build/fan-crisp-rotated.png`. Follow-up (`e2f76c0` accepted, then): bilinear
  2:1 alone under-filtered the rotated 2× glyphs (user saw jaggies from
  oversharpening); the layer's mipmap box filter is back on for tilted rows,
  which is what makes the 2× render a supersample. Crop: `build/fan-aa-rotated.png`.
  The shell now warns when a content capture cannot be scheduled (the one
  missed capture was the user dismissing the Fan by hand).
  Second follow-up: the mipmapped layer blurred the pill again (user), so the
  label layer is back on bilinear 2:1 and only the `Text` gets a nested layer
  at 4× with the mipmap box filter, pre-filtering hinted glyph edges before
  the rotated resample. Distance-field text was tried in between and was
  rougher. Crops at 4×, 3.5× and 3× (`build/fan-text{4x,3.5,3}-rotated.png`);
  the user chose `textSupersample: 3.2`.
- **Thumbnails**: previews decode at 192px (`previewDecodeSize`, near the 2×
  layer's 186 device px) with bilinear sampling instead of trilinear blending
  from the 256px cache file; hairline is 2px (`frameWidth`) with the mask inset
  to match; the framed preview crossfades over the theme icon in 220ms
  (`previewFadeMs`). Crop: `build/fan-crisp-thumb.png`. The fade itself is not
  verifiable from a still capture.

Evidence: interaction test PASS, live Fan run on Downloads (read-only) exiting
through the terminal frame, crops above. Uncommitted for the user's check.

**Blur silhouette jaggies (effect side).** Compositor screenshot
`build/desktop-fan.png` (crops `desktop-fan-{tilted,thumb,row0}.png`): the blur
behind tilted pills and thumbnail hairlines steps along the edge while the
untilted row is clean. Better Blur DX reports `alpha-mask-mode=silhouette`,
`alpha-mask-floor=0.02`. In `src/shaders/alpha_mask_core.frag` the silhouette
kernel gives the outermost partial pixel `a / neighbourhoodMax`, but any pixel
whose eight neighbours are all above the floor counts as interior and gets
coverage 1. Rotated or resampled edges are two pixels wide, so the second
pixel snaps to full blur: a one-pixel step that the client cannot smooth.
Threshold mode would use the client's ramp directly but ties blur strength to
fill alpha globally. Both remedies are effect settings or an effect kernel
change (for example a two-texel `lo` radius, or `a / hi` whenever `hi`
exceeds `a` by more than the floor), so they are recorded here and left to the
user's fork; no compositor setting was changed.

Deferred by the user until the visual rounds finish:

- Video thumbnails were subsequently authorized and implemented on 2026-09-23:
  [FFmpeg versus thumbfast-style mpv comparison and filmstrip validation](stacks-video-thumbnails.md).
  Files over 500 MB retain icons; the user verified the feature on 2026-09-23.
- Periodic preview-cache clearing as a dock background task, with access
  heuristics (hit counts or click tracking) deciding what to keep.
- Outside-click policy: host-owned dock regions (option 2) is the agreed
  direction; the user may revisit focus-only dismissal (option 3).

### Resume note — 2026-09-22 (tilted thin-line beading)

State: `master` = `4866b5e` (accepted look: 2× bilinear label layer, nested
3.2× text layer, supersampled thumbnail layer, alpha-threshold shape NOT
published). Reverted from `e639367`, kept on `parked/blur-threshold-2026-09-22`
(BlurShape D-Bus publisher; its companion effect branch
`alpha-threshold-per-surface` is installed in the user's Better Blur DX fork
and stays harmless while nothing publishes). An analytic-pill attempt
(`TooltipSurface.paintRotation`, unrotated Fan row, direct thumbnails) is in
the user's `stash@{0}` on top of that parked commit; the user judged
`4866b5e` better overall.

Diagnosis (agreed): the blur boundary is fine and tracks geometry exactly.
What steps is the thin content itself: the pill's 1px dark ring and the 2px
thumbnail hairline, resampled by bilinear sampling when the 2× layer is
rotated and minified 2:1 (`build/user-pill.png`, `build/user-thumb.png` from
the user's screenshot; content alpha ramps in `build/fan-text4x.png` are 1px).
Mipmaps remove the beading but blur the pill (rejected).

Options recorded, none implemented: (1) widen/soften the thin lines at source;
(2) analytic pill only, thumbnails as in `4866b5e` (the stash minus StackItem);
(3) replace the scene graph's bilinear layer sampling with a custom
ShaderEffect kernel (4×4 tent/Lanczos or anisotropic taps) so rotated thin
lines resample without beading, keeping everything as textures. The user
leans to (3) but wants a fresh look for a better idea. Continue in a new
session; do not commit without asking.

Follow-up: the user clarified that pills are accepted and must stay untouched.
The thumbnail coverage change and the user's subsequent square-frame/drop-shadow
styling were visually accepted and authorized for commit on 2026-09-23; see
[implementation, review tradeoffs and validation](stacks-thumbnail-coverage.md).

### Direction after thumbnail acceptance — 2026-09-23

- Keep the accepted Fan shadows. Finish Fan before starting the dedicated Grid
  polish pass; Grid's background may make thumbnail shadows unnecessary, so its
  final shadow treatment remains undecided.
- At the settings stage, expose thumbnail frame width, color/opacity and radius,
  plus a shadow on/off toggle. Turning shadows off must bypass the shadow effect
  and its offscreen layer, rather than merely setting shadow opacity to zero.
  These controls are deferred; preserve the current appearance meanwhile.
  Frame width/color/radius apply to photos: video filmstrips currently have their
  own fixed rail/hole geometry and ignore those properties. The shadow toggle
  applies to both; video-specific style controls need their own settings decision.
- At the shipping/settings stage, add a Fan video-thumbnail toggle alongside
  the other toggles. Off means video MIME icons only: bypass extraction and
  cached-preview delivery/display, while leaving photo thumbnails enabled.
  This is a deferred control, not a change to today's accepted defaults.
- The quick warm benchmark found small application GPU costs for shadows on the
  user's machine, with no observed animation-cadence penalty. See the
  [measurements and limits](stacks-thumbnail-coverage.md#performance-check--2026-09-23).

### Video review follow-up — 2026-09-23

User-accepted appearance: static opaque black rails, with no gradient or rim.
Sprockets retain the accepted 30%-opacity white fill, supplying alpha to the
existing compositor blur path. Disjoint coverage keeps the black
rail fill out of the sprockets. Geometry, video pixels, shadow settings, photo
frames and pills are unchanged. Native build and all 10 GPU checks pass,
including opaque black rails and sprocket alpha blending.
The user authorized committing this final treatment; validation completed on
2026-09-24.
The earlier filled-sprocket live Fan run passed capture and terminal dismissal
with four real-video cache hits. Captures before the final black-rail tuning:
`build/video-preview-review/filmstrip-filled-sprockets.png`
(content) and `filmstrip-filled-sprockets-compositor.png` in the same directory.
The user verified the final black-rail treatment; the GPU check measures client
alpha blending, not compositor blur strength.

The user verified and accepted video thumbnails; committed as `d1364a6`.
The independent review in `build/handoff-codex-video-review-2026-09-23.md`
then prompted bounded negative caching, one tool-availability check per adapter,
an optional `ffmpeg` package dependency, closing the source image before saving,
and correcting the interaction fixture's file MIME. No appearance was changed.
[Each finding, validation and limits](stacks-video-thumbnails.md#review-follow-up--2026-09-23).

Read-only Downloads measurement: newest 50 `.mp4` matches from 9,091 entries
(429 matches), 46 H.264 + four HEVC. First opening generated **50/50 in
7,440.22 ms**; second reused **50/50 in 9.22 ms**. Per-file cache/generation
time: min **99.82**, median **127.27**, max **295.26 ms**; slowest was 4K H.264.
HEVC samples topped out at 2160×2880, so this does not establish 4K HEVC phone
performance. No twenty-second budget exhaustion occurred; deterministic tests
cover that limit. Keep the four-second per-file timeout unchanged.

Eighteen Python tests and the QML interaction check pass. Packaging syntax and
`makepkg --printsrcinfo` pass. A live compositor capture with four real-video
links is at `build/video-preview-review/fan-compositor.png`; the accepted
shadows, opaque rails and hole proportions are unchanged. This records their
appearance rather than claiming that hole pixels exclude shadow/blur.

User checkpoint (2026-09-23): directory icons are verified correct; the earlier
blank-icon observation needs no fix. The subsequent native-action run-through
is accepted below. Dock integration precedes dedicated Grid polish.

### Native-action execution checks — 2026-09-23

Extended the existing `fileactions-test` rather than adding a separate probe.
Its **12 QtTest results pass** (including setup/cleanup): previous menu,
Properties, copy-job and drag-lifetime coverage plus actual rename, Copy/Paste,
Cut/Paste, and permanent-delete cancel/confirm. New cases verify file contents
and source existence in `QTemporaryDir` fixtures, and that pending rename/delete
dialogs retain the action owner after popup closure. The Paste check selects
the built-in action before installed service actions such as "Paste as...".
No production action or rendering code changed.

Native build passes. These action cases ran with Qt's **offscreen** platform
and real KIO workers; they establish operation/lifetime behavior, not compositor
input acceptance. A direct Wayland run of the plain test window could not open
its grabbing menu without a real input serial, so it does not establish live
Paste acceptance. Sandbox execution also cannot create KIO's runtime socket;
the passing run used desktop runtime access.

`NativeMenuTest.qml` passes on Wayland over the production Fan with the new
fixture: menu opens, Escape dismisses it, outside-click guard returns, guard
click closes the stack through the terminal frame. This validates the native
menu lifecycle, not execution of every menu action.

**User acceptance (2026-09-23):** the user completed the live Fan run-through
and confirmed all requested actions are green: Open, Open With, Copy/Paste,
Cut/Paste, Copy To/Move To, Rename, Move to Trash, Delete Permanently and
Properties. This supplies the manual acceptance that offscreen tests could not.
It does not certify every installed third-party service action, multi-output
behavior, or the separately listed drag-cancel/drop-back cases.

Disposable review folder: `build/native-action-review-2026-09-23`, with separate
named files for each operation and a `Destination` subfolder. The run-through
may rename, move or delete those files; recreate disposable inputs for a repeat.
Reopen the Fan after each accepted action. Prior user-confirmed drag delivery
and directory icons need no speculative fixes.

```sh
bash scripts/stacks-run.sh --folder "$PWD/build/native-action-review-2026-09-23" --view fan
build/stacks-native/fileactions-test -platform offscreen
```

## Run and review the first slice

### User checkpoint — 2026-09-21

The user tested the standalone views and accepted performance and filtering:
results arrived quickly with no observed hiccups. This is a checkpoint for the
bounded data/preview path, not final UI or feature acceptance. User-reported next
work: tune appearance and behavior, then fix blur teardown artifacts and occasional
one-frame retention. Preserve the accepted responsiveness while addressing these.
The runtime used is the local Quickshell build described below, with the existing
desktop Better Blur effect; no effect installation or restart accompanied this
checkpoint. Native menus, drag-out and dock integration remain open as listed above.

Requires Python 3 + Pillow and the system `quickshell` package (0.3.0 or later).
Video extraction additionally uses FFmpeg + ffprobe (verified with 8.1.2);
without those tools videos retain their MIME icons.
The development `scripts/stacks-run.sh` builds the `stacks/native` fade/frame/file-action module on
first use or source changes (CMake, C++17 compiler, Qt6 Core/Quick/Qml/Test,
WaylandClient, Widgets, ShaderTools, GuiPrivate headers, KF6 KIOWidgets/KIOFileWidgets,
KWindowSystem and
wayland-protocols).
Unchanged subsequent launches skip the build; no system-wide installation occurs.
Checkout and installed launches both use the system Quickshell; an explicit
`SURFBOARD_QUICKSHELL` command or path overrides it. See [packaging](stacks-packaging.md).
Until 2026-09-25 a private source build under `build/quickshell-local` stood in,
because the distro binary would not load here. The cause was a partial upgrade:
Arch's `quickshell` was built for a newer Qt than this machine had installed.

```sh
bash scripts/stacks-run.sh --folder ~/Downloads --view fan
bash scripts/stacks-run.sh --folder ~/Downloads --view grid
# Output-local logical placement and bounded content:
bash scripts/stacks-run.sh --folder ~/Pictures --view fan --limit 6 --pin-x 900 --bottom 90
cargo test   # the dock, its runtime and the folder adapter
# Hosted Wayland tests, in the rig (see stacks-packaging.md):
STACKS_TEST_OUTPUT=eDP-1 python3 -m unittest discover -s stacks -p test_hosted.py
```

Escape closes the standalone view (Grid clears its filter first). Open in Dolphin
and clicking a file launch its URI with KDE's native URL job. `--timeout 6000` closes after
six seconds; `--capture /absolute/path.png` saves content only, excluding compositor
blur. Use `--cache build/stack-preview-cache` for scratch preview storage. A desktop
capture at `build/stacks-grid-desktop.png` includes compositor output. A portal
warning about `org.quickshell` was observed in development; the packaged launcher
now uses the registered `surfboard-stacks` desktop ID.

References: [pin model](pin-model.md), [tooltip geometry/fade](tooltip-fade-blur.md),
[Quickshell blur](https://quickshell.org/docs/v0.3.1/types/Quickshell.Wayland/BackgroundEffect/),
[Quickshell process API](https://quickshell.org/docs/v0.3.1/types/Quickshell.Io/Process/).
Effect contract: [Better Blur RX's docs/surfboard-integration.md](https://github.com/Rudraksh88/better-blur-rx/blob/master/docs/surfboard-integration.md).
