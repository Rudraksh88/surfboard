# Dock surface port: WebKit → Quickshell QML — plan

Recorded 2026-10-31. Nothing implemented yet; this is the scope the slices below
work from.

## Goal and acceptance bar

The user's bar (2026-10-31): memory as low as it can go, animation at the
display's native refresh (120 Hz), every behaviour intact and the visuals the
same. It must not feel like anything was replaced: the only difference a user
notices is memory use. One change is allowed because it fixes a known flaw:
less shimmer while icons move (trilinear mipmaps, see Icons).

A build, a headless capture or a passing test is not acceptance. Each slice
ends with the user checking it on their real Wayland session.

## Why: measured 2026-10-31

The live dock had run for 6 h:

| Process | PSS | VRAM |
|---|---|---|
| WebKitWebProcess | 840–1115 MiB, rises then reclaims near the 1024 MiB policy base | 670 MiB, flat |
| WebKitNetworkProcess | 28 MiB | 0 |
| surfboard (host, loads WebKit) | 129 MiB | 40 MiB |
| quickshell (stacks, closed) | 118 MiB | 2 MiB |

A disposable Quickshell probe ran in a headless KWin at 1.5 scale: 23 real app
icons, mipmapped, magnifying every frame.

| Variant | PSS | VRAM |
|---|---|---|
| Empty layer-shell window | 97 MiB | 21 MiB |
| Dock, SVG icons drawn by QtSvg | 186 MiB | 65 MiB |
| Dock, pre-rasterized PNG icons | 151 MiB | 59 MiB |

Inside the existing stacks process, the dock should add about 55 MiB and 40 MiB
of VRAM. The probe had no plate stream, drag or shadows, so treat these numbers
as a floor.

Icon bitmaps account for only about 70 MiB of the WebKit total. The 670 MiB of
VRAM is most likely compositing layers: about 6–7 `will-change` layers per tile,
plus two `drop-shadow` filters per icon. That attribution is inferred, not
measured. Settings shares the dock's web process (`related_view`,
`src/main.rs:2539`), so its memory stays after the window closes.

## Architecture

- **Host stays the brain.** Window tracking, pins, config, launching and the
  helpers do not change. Only the WebKit dock view is replaced.
- **One Quickshell process for dock and stacks.** This is the lowest-memory
  option. The cost is that a crash takes down both. The host already launches
  this process, so it also restarts it.
- **Same message set, new transport.** The bridge keeps its messages: the
  `bridge.rs` tagged enum (about 60 variants) and the about 35
  `window.__dock.*` entry points. Instead of `postMessage` and
  `evaluate_javascript`, they travel as newline-delimited JSON over the stacks
  stdin/stdout channel (`stacks/native/hostchannel.cpp`).
- **One host, either frontend, during the port.** A `DockView` seam in the
  host (thin, per AGENTS.md) lets it drive the WebKit or the QML frontend.
  `SURFBOARD_DOCK_FRONTEND=qml|web` selects one, which gives A/B comparison and
  a fallback until cutover.
- **Pure JS moves over verbatim.** `zoom-envelope.js`, `dock-geometry.js`,
  `task-groups.js`, `counter-badge.js`, `color.js` and `tooltip-zones.js`, along
  with the other pure modules, are imported into QML as stacks already does with
  `FanLayout.js`. They keep their node tests.
- **Helpers unchanged.** The plate, tooltip, menu, thumbnailer and dialog
  helpers get the same streams. Plate lead, the streamed slide and the tooltip
  arrow equations carry over untouched.
- **One frame clock.** A `FrameAnimation` replaces rAF. It drives the envelope
  and feeds the plate, tooltip and input streams from the same tick.

## Visual parity

- **Icons.** The host builds the 512 px master the way the frontend does today:
  contain fit, with an area pre-shrink for sources over 1024 px. SVGs go through
  resvg, which uses tiny-skia, the closest match to WebKit's Skia. The area
  resampler in `icon-raster.js` is ported with identical math.
  - Rest and stare states show the exact-size raster on the device grid, as
    `snapRestPhase` does now.
  - Moving states sample a mip chain with trilinear filtering, the "Fix C"
    mechanism from the shimmer investigation. Two ways to fill the chain, to be
    chosen by eye in slice 2: upload the host's area-average levels explicitly
    through a native texture, or let Qt's `generateMips` box filter build them.
- **Fractional scale.** On the 1.5 output, WebKit renders at device pixel ratio 2
  and GTK scales the whole page by 0.75 every frame (`App.svelte:1111`). Qt
  renders at 1.5 directly, so icons and edges come out slightly crisper.
  **Decided by the user (2026-10-31):** render at the output's actual scale;
  the WebKit resample is not emulated. Rest rasters target round(BASE × scale)
  device px. Parity diffs at 1.5 therefore expect edge-sharpness differences
  against the WebKit reference, but not geometry differences.
- **Shadows.** The two drop-shadows (ambient and key, `App.svelte:1792`) are
  baked into each raster. CSS blur maps to a Gaussian with σ = blur/2, and the
  shadow scales with the icon as the current filter on the scaled `.ico` does.
  This avoids a MultiEffect pass per tile per frame.
  - The user ranks shadows secondary (2026-10-31): off by default for them, and
    already not free in WebKit (they drop under 5% of frames).
  - Parity open question 1 is still unmeasured: the rest shadow at
    config × (1+BUMP) versus config × scale while magnifying. Settle it with
    `web-shadow1` when shadows are implemented.
- **Badge text.** Use `Text.NativeRendering` (FreeType, as WebKit uses) with the
  same font, never distance-field text. This is the main risk to pixel
  exactness, but the user ranks it secondary: the badge is simple and expected
  to come out the same.
- **Motion curves.** CSS `cubic-bezier` curves carry over exactly. Keyframe
  animations (launch bounces a/c/m, enter/exit, pin flash) are ported as data
  and run through a small evaluator that follows CSS's per-segment timing rules.
  The JS spring and fall code moves over verbatim.
- **How parity is judged.**
  - Rest frames: diffed against WebKit reference captures of the same state.
  - Motion: frame-matched films, judged by eye on physical-pixel captures,
    never by proxy metrics.

## Native refresh

- **Render loop.** Qt Quick's threaded render loop paints on Wayland frame
  callbacks, so the clock follows the output.
- **Validate on the real display.** The headless virtual output runs at 60 Hz,
  so it cannot show 120 Hz behaviour. Check `QSG_RENDER_TIMING` and
  presentation intervals of about 8.3 ms during a sweep, a bounce and the slide.
- **Traps to check:**
  - Qt's animation driver stepping at a misreported refresh rate.
  - Commits that change only the margin and attach no buffer. The GTK plate
    once dropped to 60 Hz this way; the fix was to queue a canvas draw on each
    margin step.
  - Device pixel ratio coming from the window, not `Screen`, at 1.5.

## Slices

Each slice ends user-verified, with one package release per slice.

0. **Parity rig and reference.**
   - Run the WebKit dock in the headless KWin and capture fixed states: rest,
     sweep frames, a badge, each bounce, reveal and drag.
   - Write a parity table of every visual constant: CSS variables, keyframes,
     easing curves, shadows and sizes.
   - Record baseline memory and frame timings.
   - No product change.
1. **Seam and static dock.**
   - `DockView` seam and the JSON dock channel.
   - QML dock window in the Quickshell process, behind the environment flag.
   - At rest: pins, tasks, separators, indicators and badges, plus the input
     region.
   - Rest-frame diff against the reference.
2. **Magnification at native refresh.**
   - Envelope and geometry JS, the frame clock, and the plate, tooltip and
     input streams.
   - Rest snap and the mip and trilinear choice.
   - Hover keep-zone on raw motion.
   - 120 Hz checked on the real display.
3. **Interaction.**
   - Click, middle-click, scroll and Escape.
   - Menus and menu drop, thumbnails, the stack toggle and close-arrow
     cross-fade.
   - Launch bounces, press darkening, enter/exit and pin flash.
4. **Drag.**
   - Reorder: spring frames, fall and flip.
   - External drop gap. Qt delivers every URI, so the
     `src/drop_files.rs` workaround is not needed on this path.
   - Drag-out.
5. **Visibility.**
   - Auto-hide slide stream, reveal gate, startup reveal spring, dodge and cold
     start.
   - Startup time compared with WebKit.
6. **Cutover.**
   - QML becomes the default.
   - The Settings WebView moves to its own on-demand process that exits on
     close, so no WebKit process runs while Settings is closed.
   - The WebKit dock path stays one release as a fallback, then is deleted.
7. **Settings to QML, progressively.**
   - A QML Settings window is built behind a flag, section by section, and
     switches over when complete.
   - Then the WebKit dependency is dropped.
8. **Optional, for more memory: fold helpers into the Quickshell process.**
   - Tooltip, plate and menu.
   - Only with evidence that the exact-size plate surface for the blur fork and
     per-frame layer-surface resizing behave under Qt.

## Slice 0 log — 2026-10-31

**Parity checklist:** [qml-dock-parity.md](qml-dock-parity.md). It lists every
visual constant, keyframe, transition, rAF loop and host message, with
file:line sources, plus the web-only workarounds the port drops and 19 open
questions.

**Rig:** `~/dev/surfboard-grid-rig/parity/` (its README covers usage and the
adapter contract).

- **Setup.** The real debug dock runs in the headless KWin on a disposable
  config, which is the user's live `config.json` and their pins.
  - Every app pin is re-pointed at a fixture app that keeps the real name and
    icon; clicks never launch a real app.
  - Fixture GTK4 windows provide running, badge, minimized and active states.
- **Input** is real pointer input through KWin fake input, so one script
  drives either frontend.
- **Adapter.** A small per-frontend adapter reports tile rects, freezes
  keyframe animations at given local times, and records every message the
  frontend sends the host.

**Reference run:** `runs/web-fix1`.

- It runs the final script on HEAD 4900e7e plus the startup height fix, with
  the settled 240 px surface.
- `runs/web-ref10` is the same script on the unfixed build (205 px).

- 64 shots:
  - rest (twice), and 13 stare positions;
  - press and 16 bounce phases;
  - 8 enter and 8 exit phases, each with a settled shot;
  - drag hold and drop;
  - stack open and closed;
  - dodge hidden, revealed and rehidden;
  - untouched launch landings.
- Traces of the sweep, the drag and the dodge slide.
- Bounce variants c and m and a shadows-on pass: `web-bounce-c`,
  `web-bounce-m`, `web-shadow1`.

**Determinism.** Repeat runs of one build from one config snapshot:

- **Match to the pixel:** rest before any hover, and all 13 stare positions.
  This holds for `web-ref10`/`web-ref11`, `web-fix1`/`web-fix2` and
  `web-fix1`/`web-snap1`.
- **States after a hover** (the press, bounce phases, landings): up to about
  50 levels on icon edges, over about 2% of band pixels. Every icon except the
  just-launched ones changes, which follows the timing of WebKit's rest-raster
  refinement after magnification. That pipeline is retired by the port, so
  this is the reference's noise floor, not a target.
- **Live motion:** the drag hold and the mid-bounce shots. They are judged by
  traces and by eye.

**Inputs are frozen.** The rig reads `parity/snapshot/`, a copy of the user's
config and pins taken 2026-10-31 07:00. The live pins gained an icon
mid-session, which first showed up as a 17% "difference".

Getting there also took three rig fixes:

- **Fixture windows start one at a time.** Concurrent starts raced for focus,
  so the active app changed between runs.
- **Bounce runs last.** Freezing and seeking its animation can leave the
  icon parked mid-air.
- **Its launch is ended for good.** Killing the fixture process does not count
  as an early exit; the icon lands at the 15 s launch timeout.

Untouched launches land cleanly, both when killed and when timing out, so the
parity table's "stops mid-air" question does not reproduce without the rig's
seeking.

**Startup height race in the current dock (found, then fixed).** The icon
surface height is computed from settings the host pushes at startup
(`App.svelte:3139-3169`).

- **What the frontend sends.** At the user's settings, startup produces three
  `layout` messages: 235, 205, then the settled 240 logical px, about 90 ms
  after the second. Measured with the rig's startup trace.
- **What the old host did.** It applied each with `set_size_request` alone,
  and the window usually stayed at 205, ignoring the last request. The
  surface ended at 205 in 17 of 21 runs and at the requested 240 in 4. The
  two heights put the row about one device pixel apart.
- **Fix.** `src/main.rs` (Layout) now also moves the default size, as the
  edge strip already did. It shipped in package release 68, committed
  separately from this log. 12 of 12 runs follow the last layout:
  240, the frontend's computed height. Why the old window ignored the last
  grow was not investigated (time-boxed).
- **Effect.** The user's dock was mostly at 205, so it now sits that one
  device pixel off its old usual position, every start alike. It also always
  gets the headroom the frontend reserves for the bounce, the drag and hover.
- **Parity.** References come from the fixed build (`web-fix1`), and diffs
  check `ping.inner` first. The port sizes its surface from the same settled
  value.

**Memory in the rig** (whole dock tree, PSS, end of a full run): 874–1112 MiB.
At rest, 13 s after start, it is already 696–703 MiB: WebKitWebProcess holds
417 MiB plus 392 MiB of VRAM.

**Frame timing.** The rig's virtual output is fixed at 60 Hz: the plate
cadence is 16 ms during the sweep. The 120 Hz baseline is taken on the real
display at the start of slice 2.

**Carried into later slices:**

- **Slice 1.** Write a QML adapter that answers the rig's command set (rig
  README, "Frontend adapter contract"); then the same `drive.py` script runs
  against `FRONTEND=qml`.
  - Static-dock acceptance: `diff.py runs/web-fix1 <qml run>` on rest
    shows no geometry difference. Sharper edges are expected (true scale).
  - Compare protocol traces with `trace.py`.
  - Size the surface from settled values (see the startup height race).
- **Slice 2.**
  - Take the 120 Hz baseline on the real display.
  - Choose the mip chain (host area-average levels or Qt's `generateMips`) by
    eye.
  - Stare positions must match `web-fix1` geometry.
- **Slice 3.**
  - Bounce phases are compared at equal local animation times through the
    adapter's `arm`/`seek`.
  - Land the bounce on every end of a launch (Fix in the port).
- **Shadows.** Settle parity open question 1 when implementing them.

## Slice 1 log — 2026-10-31 (done; package releases 69–70, user-verified)

**Host seam (`src/dock_view.rs`).**

- Every host → dock call is `DockView::call(entry, args)`, with the page's
  entry name and its JSON arguments joined by ", ".
- The WebKit variant evaluates the same guarded script as before. A rig run
  matches `web-fix1` within the noise floor in every state, and rest/stare are
  identical.
- `call_bool` carries the one call whose result the host reads
  (`startVisibilityReveal`).
- `call_icons` carries `setAppMeta` and `setPins`.
- `web()` exposes the WebView for what only a WebView does: inspector,
  reload, Settings' related view.
- With `SURFBOARD_DOCK_FRONTEND=qml`:
  - no dock WebView is created, so no web or network process runs for the
    dock, and its GTK window never maps;
  - Settings builds its own WebView on the shared context.

**Surface process (`src/dock_qml.rs`).**

- Quickshell on `stacks/ui/dock/shell.qml`, speaking JSON lines.
  - Host → surface: `{call, args, reply?}`.
  - Surface → host: `{msg}` (the page's message objects) or `{reply, value}`.
- **Calls before `ready` are dropped**, as the page's guard drops them; the
  host resends its state on `ready`.
- **Restarts** come after any exit, with backoff from 250 ms to 5 s. Rig step
  `restart` kills it and the dock comes back pixel-identical.
- **One line can carry 4 MiB** (`SURFBOARD_HOST_MAX_LINE`). The HostChannel
  default stays 64 KiB for stacks.
- **Its own process for now.** It sits beside the stacks helper rather than
  sharing it: the helper starts lazily, retires without folder pins and is
  not supervised. Merging the two is a later, measured step, worth about
  70–100 MiB.

**Icons (`src/dock_icons.rs`).** Each `icon` data URL is decoded once into a
square master PNG under `~/.cache/surfboard/dock-icons`.

- Contain fit; vectors at 512 px, rasters at most 512 px and never upscaled.
- Decoding goes through gdk-pixbuf, which uses glycin.
- The surface gets `file://` URLs. A QML `Image` with
  `sourceSize` = BASE logical loads at × devicePixelRatio: the exact device
  raster, drawn 1:1 on the snapped face.

**Shared logic.** `scripts/sync-dock-libs.sh` copies `dock-geometry`,
`zoom-envelope`, `task-groups` and `counter-badge` from `frontend/src/lib` to
`stacks/ui/dock/lib/*.mjs`, because QML loads modules only from `.mjs`.

- `stacks/dock-libs.test.cjs` fails on drift. It runs in the PKGBUILD check
  and in `release-check.sh`.
- Qt 6.11's JS engine has no object spread. The two spreads in those libs are
  now `Object.assign`, with the same behaviour; frontend tests pass.

**Static QML dock** (`shell.qml`, `DockTile.qml`):

- Pins, tasks, the current-desktop filter and auto-fit go through the same
  libs.
- Separators, the fallback letter, running and active dots with glow
  (`RectangularShadow`), and the badge.
- Rest snap on whole device px.
- `layout`, `plate`, `input` and `mingeom` are deduped as the page does them.
- Instant visibility handshakes (the slide is slice 5) and the startup
  messages.
- The window maps on `setIconsStacked`, so it lands above the plate.
- The surface is sized from the unfitted icon size.

**Measured** (rig, rest; the same config snapshot):

| | Dock tree PSS | VRAM |
|---|---|---|
| WebKit (`web-fix1`) | about 700 MiB | about 440 MiB |
| QML (`qml-s1a`) | 423 MiB | 87 MiB |

- In the QML run, the dock's Quickshell is 159 MiB plus 67 MiB of VRAM (the
  probe predicted 151 and 59). The prewarmed stacks helper is 73 MiB, the
  host 118 MiB.
- **Repeatability:** two QML runs are pixel-identical, rest and stare.
- **Against WebKit at rest:**
  - plate band difference 0.00;
  - dots band 0.22;
  - per-icon best shift 0 or +1 device px, which is the half-pixel rounding
    between WebKit's 2×·0.75 grid and true 1.5;
  - Overall: max 202, mean 0.9, 5.4% of band pixels over 2 levels, all on
    edges.
- **Correction, release 69:** this log first claimed sharper edges without
  measuring them. The user saw the icons blurrier than WebKit live, and they
  were.
  - Cause: Qt's `Image` multiplies `sourceSize` by the device pixel ratio only
    for scalable formats (SVG, PDF). The PNG masters were therefore loaded at
    58 px and stretched to 87 device px.
  - Fix: `sourceSize` is given in device px (`DockTile.qml`).
  - Mean gradient inside the icon boxes, rest: WebKit 16.82, release 69 QML
    15.02, fixed 17.62. That is the true-scale sharpness, now measured.

**Open for slice 1 acceptance and after:**

- **Live check:** the user looks at the static QML dock on the real session
  (no hover, clicks or menus yet in QML mode).
- **Host diet:** the host is still 118 MiB. The icon resolver keeps every
  icon as a base64 data URL, from 1024 px sources (`src/apps.rs`), which is
  likely a large part. The QML path needs only paths.
- **glycin loaders:** one loader process lingers after a cold-cache decode,
  2–12 MiB. Check whether it exits on its own in live use.
- **Dodge (user, live, release 69): the QML dock never hid.**
  - `refresh_obstruction` found the output through the GTK dock window, which
    does not map in QML mode. It now falls back to the edge strip, a host
    surface on the same output.
  - The QML surface forwards its pointer as `surfacepointer` (enter, motion,
    leave), which the host maps onto the motion controller's handlers. A
    revealed dock therefore stays up under the pointer, and the ZPR-29 keep
    zone applies.
  - Rig `qml-fix2`: hides over a maximized window, reveals at the edge,
    re-hides when the pointer leaves, as `web-fix1` does.
- **Still missing in QML mode:** the other surface-relative monitor lookups
  (stack open position, thumbnails). Slice 3.
- **Pointer and drag handling in QML mode** (the host's motion and drop
  controllers have no WebView to attach to): slices 2 and 4.

## Slice 2 log — 2026-10-31 (done; package release 71, user-verified)

**Magnifier (`stacks/ui/dock/Magnifier.qml`).** App.svelte's
`magnify`/`recompute`/`applyHoverForTiles`, ported line for line:

- **Envelope:** 200 ms quadratic in and out. The first frame of an opening
  shows rest; reversal mid-ramp continues from where it got to; a watchdog at
  450 ms covers frames that stop.
- **Shape:** cell-averaged falloff (`zoom-envelope.mjs`), smoothed per icon
  with α = 1 − exp(−dt/62), dt capped at 64 ms.
- **Spread:** symmetric, with rigid gaps.
- **Nearest icon:** from the raw cursor.
- **Plate:** 16 ms lead, only while expanding; `snap` while magnifying.
- **Input:** the keep-zone height while hovering.
- **Host pointer seed and leave,** with the page's veto once the host has
  spoken.
- **Clock:** `FrameAnimation`'s vsync-driven time. Across a stop it advances
  by wall time, so the first frame after a parked cursor smooths over the
  same capped gap as the page's `performance.now()`.

**Tiles.**

- The face scales about its bottom centre, on top of the rest snap, which is
  carried through the zoom (parity 14).
- The exact rest raster holds until an icon grows by half a device px (1 px to
  leave it). After that, a raster of the full-zoom device size with
  `mipmap: true` takes over: Qt generates GPU box mips and samples
  trilinearly. The user judges shimmer live; host-built area-average levels
  remain the alternative.

**Tooltip text measurement.**

- The host sends the family CSS `system-ui` resolves to (`setSystemFont`).
  - That is the font Pango loads for the fontconfig alias: Adwaita Sans, live
    and in the rig. It is not GTK's font name, which is GitLab Sans live.
  - Release 71/72 sent the GTK font name, and live tooltips truncated (see
    the follow-ups below).
- Measured with the rig's `measure` command, plain weight 660 matches the
  page's text widths within 0.1 px for both fonts.
- The CSS `'opsz' 19` does not reach either font in WebKit; setting the Qt
  axis made widths 1–4 px narrower.
- All 22 tooltip widths, heights and bottoms now equal the page's.

**Edge reveal.**

- The host's edge handoff waited for the GTK dock window's after-paint. That
  window has no surface in QML mode, so the handoff now takes the edge
  strip's frame clock.
- `startVisibilityReveal` now seeds the hover from the pointer it carries, as
  the page does.
- `dodge-revealed` matches `web-fix1`: magnified under the edge pointer, with
  a tooltip.

**Measured in the rig** (`qml-s2a`/`qml-s2b`, `trace.py parity`):

- Two QML runs are identical in every state, rest through dodge.
- **Stare positions:**
  - the plate's left and right edges equal WebKit's to the pixel in every
    stare state (one state differs by 1 px);
  - the remaining difference is edge sampling (mean about 1.0, against 0.9 at
    rest).
- **Ramp:**
  - same curve and end width as the page;
  - QML's first frame comes about one frame (60 Hz) sooner after the pointer
    arrives, a latency gain;
  - up to 9 px apart at matched times for that reason.
- **Frame statistics (`SURFBOARD_DOCK_FRAME_STATS=1`):**
  - logged per hover as `[dock-frames]` in the Quickshell instance log;
  - the rig is fixed at 60 Hz, and the median interval is 16.6–16.9 ms;
  - its periodic ~120 ms stalls show up in the WebKit sweeps' input too, so
    they belong to the rig, not the surface.

**Live, release 71 (user, 2026-10-31):** "Absolutely no shimmer", "solid
120Hz", and the response is felt to be quicker and smoother.

Frame statistics from 10 hover sessions (3,429 frames) on the 120 Hz panel:

| | Page (docs/high-refresh-rendering.md) | QML surface |
|---|---|---|
| Average fps | 111 | 119.8–121.6 |
| Median interval | 9 ms | 8.25–8.37 ms |
| 95th percentile | – | at most 9.41 ms |
| Worst interval | 21 ms spikes | 10.54 ms |
| Late (over 1.5× median) | 8% | 0 in every session |

- **Mips:** Qt's GPU-generated box mips sampled trilinearly are enough. The
  host-built area-average alternative is not needed.

**Follow-ups after release 71 (user nits, 2026-10-31):**

- **Peak zoom about 1% softer than rest.** A held pose drew the mipmapped
  raster at a sub-pixel position and a non-integer scale. The page refined
  held poses with exact rasters; that step was wrongly retired here with the
  rest of its raster pipeline.
  - Now, when the magnifier settles (cursor parked, envelope and shapes at
    rest), each zoomed tile draws its exact device raster on the device grid,
    outside the scaled face and under the badge, until the next move.
  - Rig, hovered-icon gradient at three stare positions: 15.36 / 14.34 / 6.22,
    against 15.32 / 13.58 / 5.82 before and WebKit's 15.13 / 13.82 / 6.14.
- **The pose never settled:** Qt re-delivers hover events every frame while
  items move under a still pointer, and each one re-ran `magnify`. The frame
  loop therefore ran at display rate the whole time the pointer rested on the
  dock. Only a real pointer move counts now: the loop stops when parked, and
  the duplicate `surfacepointer` lines are gone.
- **Truncated tooltips live** ("Zen Brow…", "Visual Studio Co…", …).
  - **Cause:** the QML surface measured in GTK's font name (GitLab Sans) while
    the page and the tooltip helper use CSS `system-ui`.
    - On the GTK side `system-ui` is a fontconfig alias, and Pango loads
      Adwaita Sans for it, live and in the rig. The helper's label resolves to
      `system-ui,sans-serif weight=550 14px @opsz=19`.
    - GitLab Sans is narrower, so the widths sent fell 1–5 px short of what
      the helper draws, and Pango ellipsized.
    - The rig hid this because GTK's font name there is Adwaita Sans too.
  - **Release 72's first fix was wrong.** It took the wider of plain weight and
    the wght axis, still in GitLab Sans. It came from a real Qt quirk (under
    the user's fontconfig, Qt ignores `font.weight` for GitLab Sans), but it
    measured in the wrong font.
  - **Fix:** the host resolves `system-ui` through Pango
    (`src/tooltip_measure.rs`) and sends that family. The wider-of-two rule
    stays as a guard for variable fonts.
  - **Live check** with the helper's own label widths: all six names the user
    listed now get a width about 4.5 px wider than the helper needs, the same
    margin as WebKit's. `surfboard --measure-tooltip NAME…` prints the
    resolved family and Pango's widths.
- **Carried to slice 3:** the thumbnail, menu and stack anchors stream with
  their surfaces.

## Slice 3 log — 2026-10-31 (package releases 74–75, user-verified)

**Modules** (`stacks/ui/dock/`), each App.svelte's code ported as written:

- `TileSet.qml`: the page's `displayTiles` (enter and exit), launch state
  (`markLaunching`/`clearLaunching`), the pin flash. Delegates are keyed by
  tile key through a `ListModel` synced with moves, inserts and removals, so a
  task update re-reads data without recreating a tile and its animations. The
  row and its key → slot map change in one assignment, so no binding sees one
  without the other.
- `Motion.qml` and `lib/keyframes.mjs`: the CSS keyframe animations as data on
  one frame clock (bounces a/c/m, enter, exit, pin flash). The evaluator
  follows CSS: per-interval timing, a keyframe's own function for the interval
  it starts, sparse properties, `both` fills, infinite iterations, WebKit's
  `UnitBezier` solver; `stacks/dock-keyframes.test.cjs` checks each rule. An
  animation starts on the next frame, which shows its first keyframe. A
  lingering bounce ends at its next cycle boundary (the page's
  `animationiteration`, parity open question 9).
- `Interaction.qml`: press, click, middle click, right click (menus open on the
  press, as on Linux), the wheel, press darkening, the edge strip routing
  (ZPR-10), leave and cancel. A click acts only on what the press landed on,
  as a DOM click does.
- `Menus.qml`: icon and dock menus, the Recent Files gate, token checks, the
  full result dispatch, the menu's tooltip spans and the arrow anchor.
- `Popups.qml`: the thumbnail popup (dwell, corridor grace, click grace,
  picks, spec refresh) and the folder stack (open, close, close-arrow
  capture, anchor, helper warmth).
- Shared libs now also synced: `tooltip-zones`, `menu-session`,
  `recent-requests`, `folder-menu`, `menu-spec`, `thumbnail-session`,
  `stack-control`. Qt 6.11's engine has optional chaining, array spread and
  Promise, but no object spread, no `async` functions and no `setTimeout`
  (probed): `menu-spec.js` uses `Object.assign`, and `recent-requests.js` takes
  its timer functions as options.

**Tile layers** (`DockTile.qml`), as the page nests them: the face box at the
magnified size → enter/exit (transform about the face centre, group opacity,
`blur()` before the transform) → bounce or flash (bottom or centre origin,
press darkening) → the art scaled by the zoom.

- Blur: a two-pass Gaussian with σ in logical px (`dockblur.frag`, CSS
  semantics), padded 3σ. Darkening: `dockdim.frag`, an exact per-channel
  multiply by 0.72. Both layers exist only while needed.
- **Trap:** `layer.sourceRect` larger than its item squeezes the texture into
  the item's bounds (the exiting icon drew at half size). The padded items are
  now the layers themselves.
- **Trap:** `anchors.horizontalCenter` rounds to whole px
  (`alignWhenCentered`). The art centred in the magnified face snapped up to
  half a px (seen on the badge at stare positions); it is positioned
  explicitly now.
- The folder's close arrow is the host's master of `stack-close.svg`
  (`setDockAssets`, with the dock menu's header icon), cross-faded 180 ms
  ease-out against the folder icon.
- Row slide (220 ms, `cubic-bezier(0.22, 1, 0.36, 1)`) and slot flip (180 ms
  cubicOut, exact rather than Svelte's 11 sampled steps) once startup has
  settled. Separators get no enter or exit, as in the page.

**Host.**

- Stacks and the thumbnailer take their output from `dock_surface()`: the GTK
  dock window, else the edge strip (QML mode leaves the dock window unmapped).
- `surfboard-menu` loads `file://` icons as well as `data:` URIs (the QML
  dock's specs carry master file URLs).
- Reload Dock UI restarts the QML surface (`DockView::reload`).

**Port fixes.**

- **A launch ends when its process ends.** `launch_watch` already finds each
  dock launch's `app-…@….service`; it now follows it for up to 125 s (the
  longest pin launch timeout plus margin) and calls the dock's `launchEnded`
  with the desktop id once every reported process's unit has ended, however
  it ended. A launch the launcher refuses ends at once. Only systemd's
  `NoUnitForPID` counts as a process gone (a bus without systemd, as in the
  rig, ends nothing). Notification rules are unchanged. The WebKit page has no
  `launchEnded` entry, so it keeps its behaviour.
- **Every end lands through the linger:** a window, the process ending, the
  timeout and a running sibling all finish the current hop.
- **Auto-fit eases.** The drawn icon size follows the fitted one over the row
  slide's curve, with the row, the input region and the plate. Rasters stay at
  the fitted size and scale on the GPU (`retainWhileLoading` keeps the old
  raster up while the new size decodes); exact rasters are back when the ease
  ends. A new slot's width at the old size would pulse the plate by that
  width, so across the ease the plate interpolates from the width shown
  before the change to the fitted one, on the same progress: the row's edges
  move linearly in it too (the row slide takes back the slot's jump), and the
  two stay together. The surface size never changes (configured size).

**Measured in the rig.**

- **Static and magnify parity unchanged:** rest and all 13 stare positions
  equal release 73 (`qml-pkg73` vs `qml-s3stare2`, max difference 1 level);
  the zoom ramp ends 1658/1657 px; all 22 tooltips unchanged.
- **Launch bounce a:** rise per phase, 16 phases, against WebKit (same tile):
  equal at every phase within the 1 device px measuring step (peak 27.3 vs
  26.7 logical px). Like-for-like bounce shots differ by the rest baseline
  only (mean 0.77, which is the true-scale edge difference).
- **Enter:** the 8 frozen phases against WebKit, mean 0.30–0.33, at the
  baseline. **Exit:** only `exit-00` compares (0.30): WebKit's 300 ms removal
  timer drops the tile while the rig holds the animation, so its later
  reference frames show the row without it. The QML exit ends on the
  animation's own end, so a held exit stays (correct frames, not comparable).
- **Input, traced (`input` step, new):** every message equals WebKit's except
  the wheel. Popup open, click toggle (closes after the click grace), press →
  `activate`, middle click → `launch` with no bounce, the icon menu (14 items)
  and the dock menu (23 items) are equal item for item, with equal anchors,
  arrow offset, bottom and tooltip band. Shots of each state: mean 0.9–1.2,
  the baseline.
- **Wheel:** the rig's fake axis events reach WebKit at (0, 0) on the document
  root, so its icon handler never runs (a rig artifact). They did measure the
  units: a continuous axis value v is `deltaY` 2.5·v in WebKitGTK and
  `angleDelta` 12·v in Qt. A wheel notch is 40 in the page (one line step,
  what `WHEEL_STEP` was tuned to) and 120 in Qt. The surface divides by 4.8
  for continuous input (pixel deltas or a scroll phase) and by 3 for notches.
  Live check needed for both a mouse and the touchpad.
- **Auto-fit (`VARIANT` icon size 96, auto-fit on):** the Loose app's enter
  and exit change the fitted size; the plate goes 1712 → 1717 and 1715 → 1710
  smoothly over the ease, height 95 → 93 and back, no pulse.
- **Stack:** the folder shows the close arrow while open, as in WebKit.
- **Memory**, same steps with a stack opened: WebKit 825 MiB PSS and 667 MiB
  VRAM, QML 567 and 265. The dock's own Quickshell is 172–182 MiB plus
  65–75 MiB of VRAM, about 9 MiB more than release 73.
- **Real systemd** (`cargo test -- --ignored real_launch_units`): every probe
  launch reports its end (exit 0, exit 1, 127, a signal, a 10.5 s and a 30 s
  run); the last three runs pass that check. The test's instant exits got a
  0.5 s sleep: the harness read their PID after the unit was gone. Its
  journal-text check failed in 2 of 7 runs (the journal had not taken the
  line yet), a flake in code this slice does not touch.

**Live, release 74 (user, 2026-10-31):** "Verified all and all flawless",
including the wheel on a mouse and the touchpad, bounce landing on process
end, menus with header icons, the popup and stacks. Two nits, fixed in
release 75 (user-verified):

- **Auto-fit flashed the fallback letter for a frame** on every fitted-size
  change (and when the icon size setting changed); the scale itself was
  smooth. A new `sourceSize` reloads every raster, and the tile hid a raster
  and showed the letter whenever its status was not `Ready`, so
  `retainWhileLoading` never got to show the old image. Rasters are
  `IconImage` now, which counts a reload of an image it already had as
  painted, and the letter shows only without a usable icon, as the page's
  (no `icon`, or a decode error). Rig, the auto-fit variant's two fit
  changes, measured once each event settles: the old rule showed the letter
  on 34 tile reloads, the new one leaves no tile blank.
- **No pin flash from Dolphin's Add to Dock** on an app already pinned; the
  stacks menu's Add to Dock did flash. The D-Bus path behind
  `surfboard --pin` never sent `pinResult`; it does now, for both frontends.
  Rig step `flash` (new): the flash arms from `--pin`, and its 8 held phases
  match WebKit's (icon size per phase within 1 device px, whole frames at
  the rest baseline). (A drop on the dock flashes too; drag is slice 4.)

**Not covered yet:**

- Escape: the dock window takes no keyboard focus in either frontend, so the
  page's handler never runs; the QML one is ported as written and equally
  unreachable.
- The pin flash is not exercised by the rig.
- A hidden dock's bounce clearance track belongs to the visibility slide
  (slice 5); the QML hidden dock is still opacity 0.

## Slice 4 log — 2026-10-31 (package releases 76–77, user-verified)

App.svelte's drag code, ported as written (parity section 15 and 16):

- **`Reorder.qml`** (not `Drag`: that name is QtQuick's attached type). A
  left press on a pinned tile, separators included, becomes a drag after 6 px.
  The row freezes: no zoom or tooltip, the plate at rest, and the whole window
  as the input region from the lift until the follower has handed back, with
  `reorderdrag` around it. The target slot is the nearest resting centre
  among the pinned tiles, switching only when 6 px closer; neighbours shift by
  the dragged tile's own footprint, eased 110 ms ease-out. Leaving the zone
  (above the lifted footprint, or 120 px past either end of the pill),
  Escape or a cancel abandons it. A release reorders locally, adopts the new
  pin order before the host echoes it, sends `reorder`, and lands with the
  commit spring; the zoom resumes on the next real move and the trailing click
  is swallowed. Task updates mid-drag refresh tile data but hold the
  arrangement; the row reconciles once the follower hands back. A bouncing
  tile stops while dragged and resumes if still launching.
- **Springs:** `dampedSpring` and the commit and fall parameters verbatim
  (680/540 ms, 82/66 steps, ζ 0.38/0.46, ω 18.5/19, stretch and skew; the fall
  650 ms, 60 steps, ζ 0.45, ω 20). The page samples the response at those
  steps and WAAPI plays linearly between them; the follower does the same, on
  the frame clock.
- **Handoff:** for two frames after a release the shift does not ease and no
  slot flips, so the shifted neighbours take their new slots without moving.
- **`DragFollower.qml`:** the icon (or letter, or line) at 1.25, with
  translate, scale, stretch and skew about its centre in one matrix, from a
  raster sharp at the lifted size. While icon shadows are off it carries the
  page's lift shadow, `drop-shadow(0 10px 18px rgba(0,0,0,0.5))`, which fades
  over 340 ms ease-in as it lands: the blur shader gained a drop-shadow mode
  (black at the blurred alpha).
- **Abrupt rest:** a drag or a drop takes the row back to rest in one frame,
  as the page does: icon sizes snap, positions ease 110 ms (the page's `.icon`
  transition, which also carries the drag shifts).
- **`ExternalDrop.qml`:** a `DropArea`. The row opens a slot where the drop
  would land (the placeholder is part of the drawn row, so the plate, the row
  slide and the flips follow), with its mark while the drag is over; a drop
  holds the slot until the created pins arrive in the same update, or 400 ms;
  `dropResult` flashes what was already pinned and closes the slot. Qt hands
  over the drag's whole URI list, so the host's GDK file-list workaround
  passes it through untouched.
- **Host:** DnD makes no pointer crossings, so the surface reports a drag's
  presence (`surfacedrag`), which holds an auto-hidden dock up as the
  WebView's drop controller did.

**Measured in the rig** (new steps: `dragout`, `drop`, with a layer-shell
drag source, `drag-source.py`):

- **Messages:** the drag sends `reorderdrag on`, the full-window input,
  `reorder` with the same 23 pin ids in the same order as WebKit, then the
  rest input and `reorderdrag off`, in the page's order. Both drops send
  `pindrop` at index 7, as WebKit does.
- **Shots against WebKit** (`web-s4a`, `web-s4out`): drag hold, drag landed,
  both drops over, settling and landed are at or under the rest baseline
  (mean 0.29–0.79 against 0.77). The follower, its lift shadow, the shifted
  neighbours, the slot's mark and the landed pin with its tooltip all show
  as in WebKit.
- After a drag out the QML row is pixel-identical to its own rest (WebKit's
  differs by its post-hover raster refinement, its known noise).
- Rest, stare, restart and dodge equal release 73; the zoom ramp and all 22
  tooltips are unchanged.
- The springs' motion between frames is not captured by the rig's shots;
  judged live.

**Live, release 76 (user, 2026-10-31):** "all behavior identical to WebKit
and as expected". One nit, fixed in release 77: when an external drag opened
or closed its slot, the separator and the icons around it ran into each
other while the row moved.

- **Cause:** each tile flipped from its slot and the row's widths, two
  bindings updated by separate notifications. Mid-update a tile saw its new
  slot with the old widths, flipped from there and jumped the rest unflipped.
  A rig probe of the drop step: every shifted tile flipped by one slot
  (66 px) except the one after the separator, which flipped 22 px and jumped
  44 px (the separator's width difference). The same path served a tile
  entering or leaving and an auto-fit change.
- **Fix:** each tile's resting left edge and slot come from one snapshot of
  the row and its geometry (`restLayout`), keyed by tile; a tile flips only
  when that snapshot moves it to another slot. Probe after the fix: all 83
  flips exactly one slot, no unflipped jump. Drop and drag shots are
  unchanged. User-verified live; auto-fit "feels smoother too".

## Slice 5 log — 2026-10-31 (package release 78, user-verified)

App.svelte's visibility and startup code, ported as written (parity sections
17, 18, 10a, 6, 14, 21a, 24):

- **`Visibility.qml`:** the slide ramp and the reveal gate.
  - One frame clock moves the row and streams `slideprogress {generation, p,
    travel}`, evaluated 16 ms ahead and deduped. The curve is the page's own
    Newton solver for `cubic-bezier(0.4, 0, 0.2, 1)` (`lib/slide.mjs`, tested
    in `stacks/dock-slide.test.cjs`). Duration is `animation_ms × |target −
    from|`, travel is measured at ramp start (`BASE + PAD_BOTTOM + bottomFill
    + 12`), t0 is the first frame, and every ramp cancels and reschedules.
  - The reveal gate as the page has it: prepare (hidden pose, two frames,
    `revealready`), a mid-hide reversal answering at once,
    `startVisibilityReveal` refusing a stale generation, `revealfinished` and
    `hidefinished` one frame after the last ramp frame, and the 80 ms
    post-hide normalize.
  - The hidden pose is the row translated off screen (a `Translate` on the
    tile layer, not on the input handlers), never opacity.
  - **Input.** The host's input gate acts on the WebKit window and never
    reaches this surface, so the surface's mask carries it. The mask is empty
    from a hide until the reveal lands. It is restored on the last ramp frame,
    so the region commits before `revealfinished` and before the host opens
    the edge strip's hole.
  - A streamed hide eases the zoom out with the slide (ordinary leave). An
    edge reveal with a pointer seeds the hover with the slide.
  - A bouncing tile gets its hidden clearance track (`clearance·(1 − p)` at
    the live zoom, the worst case while parked) on the layer around its
    bounce.
  - `SURFBOARD_REVEAL_DEBUG` logs `[slide]` lines. `SURFBOARD_SLIDE_STALL_MS`
    is kept as the test scaffold: it blocks the thread between scheduling a
    reveal and its first frame.
- **`Startup.qml`:** the startup reveal sequence.
  - The sequence: wait for the row and `slideReady`; with no tiles, done at
    once. Otherwise `startupdone` one frame after the tiles are marked
    mounted; the decode wait (every raster painted, or 90 ms); the resting
    plate; the 55 ms plate lead and the stacked gate (or 2 s); two frames;
    `startuprevealstarted`; the springs. Done comes at `760 + min(n − 1,
    100)·22 + 90` ms. Tiles that arrived during the reveal then enter, and
    the stored pointer is replayed a frame later.
  - **The spring is data:** `startup-icon` in `lib/keyframes.mjs`, sampled
    from `dampedSpring` at 77 offsets with the page's `toFixed` rounding and
    played linearly between them. Motion gained a per-tile delay (`both`
    fill holds frame 0 through it). Tests check it against the page's
    formula.
  - **Before startup is done:** the tiles are invisible; the dots stay at
    opacity 0 with their scale and colour transitions off, then fade in
    over 180 ms `ease` at done; the row slide and flips are off; hover is
    suppressed and a host seed is stored. The plate waits for the startup's
    resting width, except that the zoom's teardown sends it, as the page's
    `resetZoomState` does: a cold hide therefore sends the plate at once.
  - The reveal draws only the tiles it froze, in their order (the page's
    `visualTiles`). The stacks helper warms at done.
  - The spring has no blur, so its layer exists only while its opacity is
    under 1 (group opacity: the badge over the icon), with the blur effect
    passing through at σ 0.
- **Map order.** The window maps on `setIconsStacked`, which follows the
  plate's map; the plate maps on its first width, which the startup sends.
  So the sequence runs before the window maps. Until then `PanelWindow`
  reports a placeholder width of 100, so the screen's width fits and centres
  that first plate (`surfaceWidth`). The first build deadlocked here: the
  plate was gated behind a sequence that waited for the map.
- **Shared helpers:** `FrameQueue.qml` (`requestAnimationFrame`) and
  `FrameStats.qml`. `[dock-frames]` lines now name their motion: `hover`,
  `slide-in`, `slide-out` (with `-cut` for a retargeted ramp) and
  `startup`.

**Rig additions** (`~/dev/surfboard-grid-rig/parity`, README updated):
`startup` (surface restart, spring held at 8 phases), `coldhidden`, `bouncehide`
(both frontends), `hoststart` (warm restart of the whole host, timed through
each adapter's wall-clock `origin`), and a `restart-startup` trace.

**Measured in the rig:**

- **Slides against WebKit** (dodge trace, per generation, 60 Hz virtual
  output, `animation_ms` 300):
  - same travel (90), same first and last values, and the acks one frame
    after the last ramp frame;
  - 18–20 frames over about 300 ms;
  - worst |Δp| at matched times 0.05–0.16, which is one 60 Hz frame of
    phase.
- **Dodge shots** equal release 77: hidden and rehidden identical to WebKit,
  revealed at the baseline.
- **Bounce while hidden** (`bouncehide`, the bounce held at its apex):
  - the hidden shot is identical to WebKit's and empty (only the screen's
    last row differs, the window's edge);
  - the revealed apex is at the baseline (mean 0.90).
- **Cold start hidden** (`coldhidden`): the surface restarted under a
  maximized window sends the resting plate and `startupdone`, nothing shows,
  and the edge reveal slides up. The dance starts 84 ms into the slide; the
  stored pointer is replayed after `startuprevealdone` (the row magnifies
  with its tooltip); the next hide eases the zoom out with the slide.
- **Startup springs** (`startup`): all 23 tiles held. At t = 0 only the plate
  shows; the icons fade, rise and grow through t = 40–140 ms; the badge fades
  with its icon; no dots before done, dots after. The held final frame
  differs from rest only by the spring's 0.0024 residual, which the page
  also holds until it cancels the springs.
- **Startup time**, warm restart of the whole host (`hoststart`, release
  host, the user's dodge config, so every start is a cold-hidden start,
  4 runs each), in ms from spawn:

  | | `ready` | `startupdone` | `startuprevealstarted` | `revealfinished` | `startuprevealdone` |
  |---|---|---|---|---|---|
  | QML | 306–332 | 738–923 | 871–1054 (mean 936) | 1119–1288 | 2340–2539 (mean 2447) |
  | WebKit | 346–374 | 904–967 | 1161–1235 (mean 1202) | 1409–1497 | 2501–2575 (mean 2541) |

  The 300 ms row-stability wait and the 1.3 s dance dominate both.
- **Memory** at rest just after that start (the dock's process tree): QML
  372–385 MiB PSS, WebKit 582–605.
- **Full runs** of the checkout and of the installed layout (release 78):
  - rest, stare, the zoom ramp (ends 1659/1658 px), all 22 tooltips and
    dodge equal release 77;
  - only live-motion states differ.
  - With the release host, `drop-new-settling` already shows the landed pin
    (the references used the debug host).
- **The first start in any rig run is degenerate, in both frontends.** The
  debug host's Ready burst takes about 370 ms (2.3 s on a cold icon cache),
  longer than the 300 ms `slideReady`. So startup finishes on an empty row,
  with no dance, and the tiles then enter with `icon-enter`. WebKit's
  reference trace shows the same. With a warm release host (`hoststart`,
  `startup`) the dance plays.
- **Frames** (60 Hz virtual output):
  - slides 19–21 frames, p50 16.4–17.1 ms;
  - the startup springs 63–72 frames;
  - the rig's periodic ~120 ms stall hits about one slide in three.
  - 120 Hz is for the real display.

**Live, release 78 (user, 2026-10-31):** "Verified and stress tested live.
Everything flawless. All native refresh (120Hz)." Their log of a hide/reveal
spam session (90 lines):

- every slide at 119.3–121.5 fps, p50 8.23–8.66 ms, max 10.66 ms, no late
  frame: full slides 28–36 frames, retargeted ones (`-cut`) 17–34;
- the hovers between them at 119.6–120.1 fps; one late frame in all of them
  (15.44 ms).

One nit: during hide/reveal spam a bouncing icon can look sped up, and an
icon under the cursor can snap (or snap at peak zoom). Release 79 fixes two
causes, user-verified ("Now it feels correct").

- **Peak-zoom snap.** When the zoom parks, the exact device raster (stare)
  swapped in even while the row was still sliding. The page defers that
  refine while a slide is in flight (parity 14). The stare rasters now wait
  for the slide to end.
- **The bounce's hidden track** (a deliberate departure from the page,
  whose formula has the same flaw). The page scales a clearance at the live
  zoom by `(1 − p)`. At the user's max zoom of 2 that clearance goes from
  30 px at rest to 107 px at full zoom. On a reveal under the pointer the
  zoom arms with the slide, so the clearance triples mid-reveal: computed
  for the user's geometry, the bouncing icon drops 18 px over the first
  50 ms while the row rises, then rushes up 138 px in 150 ms against the
  row's 82. Every spam retarget repeats it.
  - Now the track is linear in the ramp's progress, from where it was at
    the ramp's start to where it must end: 0 shown; hidden, the clearance
    for the zoom at the ramp's end. A hide at least as long as the 200 ms
    zoom-out ends at rest, so that is the 30 px rest clearance.
  - The track is continuous across retargets and moves at a constant 1.33×
    the row's speed. Parked hidden it is still the worst case, and the
    switch to the needed clearance at a reveal's start happens off screen,
    as in the page (`lib/slide.mjs` `trackOffset`, tested).
- **Rig:**
  - the bounce held at its apex is still invisible while hidden;
  - the held and revealed shots equal release 78's and sit at the WebKit
    baseline;
  - stare, dodge and cold-hidden shots are unchanged, in both the checkout
    run and the installed release 79.

**The track's length, from the keyframes (release 81, user-verified).**

- **Tried and rejected: front-loading the track.** Spending the extra travel
  while the row is below the edge does not work. The hidden row sits only
  the 12 px gap below the edge, so a hop at its apex is back on screen 25–67
  ms into a reveal. Simulated for the user's geometry, `(1 − p)^k` with k =
  2–4 hides almost none of the travel, and raises the bouncing icon's
  visible peak speed from 1.33× to 1.6–2.3× the row's.
- **Release 80 (test, not committed): only what the hop needs.** The page's
  clearance has a 30 px floor, takes every bounce variant, and ignores the
  edge gap. The running variant's exact hop, beyond the gap, plus 2 px is
  17 px instead of 30 at base 58 (speed 1.19× instead of 1.33×). The user:
  the same to the eye, no glitches.
- **Release 81: both values come from the keyframe data that plays the
  bounce.** `lib/keyframes.mjs` gains `peakOverflow`, the highest point of
  the face's top during one iteration, read at every keyframe plus 240
  samples (for curves that overshoot), and `hopAbove`, which adds the
  magnified face's own growth. Three places use it instead of hand-written
  variant terms:
  - the slide's track, for the hops that can be running (those playing
    now, and the one a launch would start) at the zoom at the ramp's end;
  - the parked hidden track: every launch animation at full zoom, so a
    launch starting or the setting changing while hidden needs no re-park;
  - the window's bounce headroom.
  - On top: an explicit allowance for anything a launching tile draws
    above its face (`launchBleed`, 0 today; icon shadows' upward reach goes
    there once they are drawn) and 2 px for device-pixel rounding.
  - Adding, removing or tuning a launch animation is then a change to its
    keyframes only. The table in `lib/slide.mjs` from release 80 is gone.
- **Measured:**
  - unit tests match the hand-written rises (a 27 px, c 0.42·size, m
    0.38·size);
  - the window height is unchanged (240);
  - variants a, c and m held at their apex while parked hidden show
    nothing;
  - the installed release 81 equals release 79 on stare, the held startup,
    dodge, the bounce held while hidden, and the cold-hidden start.

**Not covered yet:**

- The login's real timing (the rig's `hoststart` is a warm restart).
- `shell.qml` is at 729 lines, past the ~500-line review mark. Candidates to
  split out: the host streams (`publish`) and the tile delegate.

## Slice 6 log — 2026-11-01 (package release 82, user-verified)

**Decisions (user, 2026-11-01):**

- Settings gets its own process; the host keeps every setting's logic.
- The parked Settings-opening work (`src/settings_open.rs`,
  `src/surface_alpha.rs`, `docs/settings-opening.md`, `stash@{0}`) stays
  parked. WebKit Settings retires in slice 7: Settings moves to
  Quickshell/QML, so the WebKit window is not optimized further.
- Icon shadows: the QML dock leaves the setting unimplemented. Removed for
  the release (2026-12-05): the Settings group, the config and patch fields,
  and the reset target. Configs and presets that still carry `icon_shadow`
  load as before, and the key drops out at the next save. The drag's lift
  shadow showed only while the setting was off (the page's rule). It now
  always shows, which matches what the QML dock draws. User-verified live,
  release 160.
- The QML dock menu leaves out Open Web Inspector and Show Layout Bounds
  Overlay. Settings' Advanced section hides its Open Web Inspector button the
  same way (it opened the dock page's inspector).
- Escape stays unreachable, as in both frontends before.

**QML is the default.** `SURFBOARD_DOCK_FRONTEND=web` selects the WebKit page
for this release; the WebKit dock path is deleted after it. In QML mode the
host now creates no WebKit object at all: the dock's `UserContentManager` is
made only for the page. That alone took the host from 94–95 to 82–85 MiB PSS
at rest in the rig.

**Settings measured first** (rig `settings` step, QML dock, release host;
opened from the dock menu, scrolled, closed through KWin, twice; the dock's
process tree):

| Point | Release 81 code | Own process (release 82) |
|---|---|---|
| Before Settings | 433 MiB, no WebKit | 433 (checkout) / 403 (package) |
| Open | 722: web 223 + network 24, host 126 | 757: Settings process 74 + web 225 + network 24 |
| 10 s after close 1 | 712, web + network still running | 422, no WebKit |
| Open again | 827: two web processes (166 + 178) | 713 |
| 10 s after close 2 | 821, three WebKit processes | 415 (checkout) / 400 (package), no WebKit |
| Host after the closes | 120–126 MiB | 76–77 MiB |

The in-host Settings built a fresh WebKit context on every open in QML mode
(there is no dock page to relate to), and its web and network processes
never exited after the window and view were destroyed: about 200 MiB per
open, cumulative.

**Settings in its own process.**

- `surfboard --settings-surface <width> <height>` (`src/settings_window.rs`)
  owns the window, its WebView and the window chrome (moved unchanged from
  `src/main.rs`: input mask, app id, header drag, edge resize, double-click
  zoom, size tracking). It acts on the page's window commands (close,
  minimize, zoom, overlay state) itself and exits when the window closes; its
  WebKit processes go with it.
- The host side is `src/settings_view.rs`, a seam like `DockView`:
  `call(entry, json)` is `window.__settings.<entry>(json)` in the page's
  terms, so the QML Settings in slice 7 can take the same calls. JSON lines
  over stdio: host → window `{"call", "args"}`, `{"present"}`; window → host
  `{"msg"}` (page messages), `{"opened"}` (size and input mask), `{"size"}`
  (a user resize, coalesced 300 ms as before), `{"closing"}`.
- Same binary, so KWin sees the same executable (grant, window class) and the
  Better Blur rules match as before; the window keeps the dock's application
  id at its first map, then takes `surfboard-settings-surface`. It is started
  from `/proc/self/exe`, so an upgrade or rebuild that replaces the binary
  cannot stop Settings from opening (the first build used the executable's
  path, and a rebuild during a rig run made Settings fail with "No such file
  or directory"); it renames itself from `exe` to `surfboard`.
- Shared start-up (`prepare_display`): the transparent-window CSS and the
  EDID shim for WebKit's 120 Hz vblank. The first build without them painted
  an opaque window (caught in the rig shots).
- The host hands freed heap back (`malloc_trim`) when Settings closes.
  Serving Settings (snapshots, the catalog, preset scans) left 9 MiB of free
  heap in the host; with the trim it ends below where it started.
- Settings shots (open, scrolled) are pixel-identical to the in-host window.

**Settings lifecycle in its own process** (rig `settingslife`, checkout and
the release 82 package, QML; and the checkout with `web`):

- header drag 511,106 → 571,131; right-edge resize 898 → 946;
  double-click zoom to 1200 high (vertical maximize; the zoom's KWin script
  matches the window by pid, now the Settings process's) and back;
- minimized through KWin, then Settings… again: restored and active;
- the red close light: no window, no Settings process, no WebKit process;
  `config.json` keeps 946 × 988 and the reopen uses it;
- the host SIGKILLed with Settings open: all eight processes of the
  Settings tree are gone 3 s later (it closes on stdin EOF);
- with `web`, the Settings tree's WebKit processes exit on close and only
  the dock page's remain (tree 697 → 682 MiB over two cycles).

**Open latency** (Enter in the dock menu to KWin's `windowAdded`, wall clock,
60 Hz headless rig, one sample each):

| | First open | Reopen |
|---|---|---|
| Release 81 (in host) | 434 ms | 22 ms |
| Release 82 (own process) | 135–179 ms | 143–152 ms |

A reopen now pays the process start before the window maps. The page's
content loads after the map in both (release 81 in QML mode also started a
fresh web process per open), so the visible difference is smaller; that was
not measured. The blur-before-content opening issue is unchanged (parked).

**Asterisk badge.** `DockTile.qml` draws the page's SVG (a 24-unit box,
three 14-unit strokes of width 3 with round caps) as three rotated
round-capped rectangles, sized by `asterisk_size`, in a circular badge. They
stay sharp under the zoom's scale. Rest shots against WebKit (`web-s6ast1`,
`qml-s6ast1`): same glyph, size and weight, within the half device px the
count badge already sits at.

**Release 82, installed layout** (`qml-pkg82` against `qml-pkg81`): stare,
startup, dodge, bounce-while-hidden and cold-hidden shots equal release 81
(max 2 levels). `bouncehide-rest` differs only in the fixture windows'
stacking and two running dots, because this run's `input` step had clicked a
group tile first. The dock menu's Dev Tools section lists Reload Dock UI and
Restart Surfboard only.

**Live, release 82 (user, 2026-11-01):** everything listed checks out.
"Asterisk Badge actually looks better than it was in webkit." "Settings
feels just like before."

**The count badge's label (releases 83–84, user-verified).**
The user saw the count off centre and pixellated (the asterisk was crisp).

- Pixellated: the label was `Text.NativeRendering`, a FreeType bitmap at
  the resting size inside the art, which the zoom scales; magnified, the
  rig shows the "3" as stretched texels. WebKit drew the badge in a
  full-zoom box (parity 25.6), so its glyph never upsampled. The label is
  now `Text.CurveRendering`: the outlines are drawn in the shader, sharp at
  any scale, as the asterisk's shapes are. Unhinted
  (`PreferNoHinting`), so its metrics match the outlines.
- Off centre: the page centred the line box and the user had added a lift
  by hand (parity 26.14); the port carried the lift onto Qt's different line
  box, and `anchors.centerIn` rounds to whole logical px (1.5 device px).
  The label is now placed so its ink (`TextMetrics.tightBoundingRect` of
  the string) is centred on the badge, with explicit x/y and no offsets.
- Measured, the ink box's centre against the badge circle's, device px
  (dx right, dy down):

  | | Rest | Magnified |
  |---|---|---|
  | WebKit (`web-fix1`) | 0, −2 | −0.5, −2 |
  | Release 82 (`qml-s5full`) | +1, −2 | +1.5, −3.5 |
  | Release 83 (`qml-s6badge1`, `qml-pkg83`) | 0, −1 | 0, −1 |

  The remaining −1 is within the threshold measure's noise. Release 83's
  stare shots differ from release 82 only on the digit.
- **Release 84.** Live, the user kept the lighter outlines ("looks exactly
  like macOS") but saw 2 and 4 sit lower than 3 and 5. The rig's new
  `badgecounts` step (counts 2–9) shows the rule is the digit's bottom, not
  its parity: ink boxes come back whole-pixel, so a round bottom (3, 5, 6,
  8, 9) rounds a pixel below the baseline and a flat one (2, 4, 7) does
  not. Centred on their own boxes, the flat digits sat 1–1.5 device px
  lower when magnified (dy +0.5 to +1.0 against −0.5). Now the vertical
  centre is one band for every digit (the ink of "0123456789") and the
  horizontal centre is the count's advance (tabular digits are drawn centred
  in it; their ink boxes put 2, 5 and 7 up to 1 px right). Release 84,
  every digit 2–9 at rest and magnified: dx −0.5 to +0.5, dy −1 to −0.5.
  The user, live: "Its fixed."

**The WebKit dock path deleted (release 85, user-verified).**

- **Frontend:** the dock page (`index.html`, `main.js`, `App.svelte`,
  `app.css`) and its raster-worker libraries are gone; the frontend builds
  Settings alone. The pure libraries the QML dock shares have their source
  in `stacks/ui/dock/lib/*.mjs` now (`sync-dock-libs.sh` and the drift test
  are gone), with their tests moved to `stacks/dock-*.test.mjs`. Settings
  takes the folder menu's Sort by list from there (vite's dev server is
  allowed that folder).
- **Host:** `DockView` is the QML dock (an alias of `QmlDock`). Gone: the
  page's WebView and controllers, the GTK dock window (never mapped under
  QML) with its input-region code and the plate handshake's re-map half,
  the output-scale push, `src/drop_files.rs`, and the commands only the page
  sent (`inspector`, `setsurfacesettings`, `setlayoutsettings`,
  `setmenusettings`, the `openplace` alias). `dock_surface()` is the edge
  strip's surface, as QML always got. `unlock_high_refresh` and the EDID
  shim's start-up moved to the Settings process, the only WebKit user left;
  the host's `main.rs` no longer imports WebKit.
- **Dev tools:** Open Web Inspector and Show Layout Bounds Overlay are gone
  from the dock menu's spec and from Settings' Advanced section.
- **Kept, unchanged in behaviour:** the host's pointer-occlusion check only
  ever looked at the GTK dock window's bounds, which do not exist under QML,
  so it never fired for the QML surface's pointer reports; those calls are
  removed. The edge strip's checks stay. KWin moves pointer focus to a
  covering window itself: live, switching to a keep-above window with the
  pointer on a zoomed dock moved the pointer to that window, and the user
  has never seen the edge-reveal case misbehave. No change planned.
- Rig: full runs of the release 84 and 85 packages back to back
  (`qml-full84`, `qml-full85b`, 136 states each): 130 equal within 2
  levels; the other six are icons caught at different moments of a launch
  bounce or a drop landing. Settings leaves no WebKit or Settings process
  after closing, and none after the host is killed.
- Two commands neither surface sends (`setmatch`, `setrecentslimit`) are
  not WebKit code and stay for now.

**Not covered:**

- Later, not slice 6: the host diet (a `malloc_trim` after startup would
  take the host about 7 MiB lower, from the trim experiment) and folding the
  dock into the stacks process.

## Slice 7 log — 2026-11-01 (Settings to QML; stages 1–4 = releases 86–94)

**Decisions (user, 2026-11-01), from the measurements below:**

- Settings runs in its own Quickshell process on open (app id
  `surfboard-settings-surface` through `QS_APP_ID`) and exits on close.
- The window chrome is Quickshell's FloatingWindow, with no native helper:
  a frameless flag, a Region input mask (two rects and four ellipses for the
  radius-20 corners), `startSystemMove`/`startSystemResize`, and zoom run by
  the host on the Settings process's pid.
- Parity follows the dock's rule: true 1.5 scale with identical geometry,
  rig A/B shots of WebKit and QML per state, and the user's eye.
- Progressive switch-over behind `SURFBOARD_SETTINGS_FRONTEND=qml` (WebKit
  stays the default). Stages: (1) window, chrome, sidebar, scroll pane and
  Appearance; (2) Layout, Behavior, Window previews; (3) Files and menus,
  Stacks; (4) Presets, Advanced, Updates; (5) QML default. Deletions,
  including the parked Settings-opening files, are asked about at the switch.

**Which process (probe, headless KWin at 1.5, a Settings-like page of 42
rows):**

| | Own Quickshell process | Inside the dock's process |
|---|---|---|
| Open | 117 MiB PSS, 98 VRAM, 30 GTT | +45 PSS, +79 VRAM, +22 GTT |
| After close | nothing | +25–28 PSS, +55 VRAM, +22 GTT stay (LazyLoader off + `gc()`, two cycles) |
| Start → first frame | 200–430 ms | 70–190 ms |

Importing the native module (HostChannel) costs about 1 MiB.

**Structure** (`stacks/ui/settings/`):

- `shell.qml` is thin: Host, the window, `ready`.
- `Host.qml` holds the JSON-lines protocol: the `window.__settings` entries,
  `{"msg"}` out, the window's own lines, and the six patch channels on a
  FrameAnimation clock in place of requestAnimationFrame.
- `SettingsWindow.qml`: the window, mask, opening size, the kept user
  resize, close, minimize, zoom and present.
- `WindowFrame.qml`: the drag band and the resize edges.
- `Sidebar.qml`, `TrafficLights.qml` and `SectionPane.qml` (title, scroller,
  fades, lerped wheel, overlay scrollbar, a Loader for the section).
- `Style.qml` (tokens) and `Overlays.qml` (the overlay layer: one menu or
  picker at a time, and the tooltip) are singletons.
- `controls/`, one file each: FormRow (the shared row: label, changed dot,
  hint, hairline, and the source/base/key/channel binding), SliderRow,
  RangeSlider, StepperField, ToggleRow, Switch, PopupRow, PopupButton,
  PopupMenu, ColorRow, ColorWell, ColorPicker, HueStrip, HexField, Swatch,
  OutlineStyleRow, GroupBlock, GhostButton, ChangedDot, Tip, TooltipLayer,
  OverlayScrollbar, Icon, UiText, Box, BoxShadow.
- `sections/`: AppearanceSection, PlateRows.
- `lib/*.mjs`, with node tests in `stacks/settings-*.test.mjs` (20 tests):
  `settings-channel` (no object spread, with a timer injected),
  `settings-baseline` and `color` (ported with their tests), plus
  `slider-value`, `overlay-place`, `scroll-fx` and `window-frame` (the Rust
  drag/resize tests, ported).
- `assets/`:
  - the Lucide icons, white (opacity tints them);
  - the control glyphs;
  - the wordmark and the photographed outline pills;
  - the two drawn dock-plate thumbnails, pre-rendered from the page's SVG
    (it used `feGaussianBlur`) with rsvg-convert at 3×.

  The CMake install now copies `*.svg` and `*.webp` too.
- Two shaders in the native module:
  - `boxshadow.frag`: CSS box-shadow for a rounded box, Gaussian σ = blur/2,
    outer shadows clipped outside the box and inset ones inside, as CSS paints
    them;
  - `clipfade.frag`: a rounded clip plus the scroller's edge-fade mask.

**Host:**

- `settings_view.rs` starts the QML shell when the flag is set, through
  `stack_runtime::hosted_shell` (the dock uses it too now).
- It passes the size as `SURFBOARD_SETTINGS_WIDTH`/`_HEIGHT` and sets
  `QSG_DISTANCEFIELD_ANTIALIASING=gray`.
- It runs a `{"zoom"}` line through the new `settings_zoom.rs` on the child's
  pid; the WebKit process calls the same module with its own pid.
- The line limit is 64 MiB: the `applyCatalog` line carries every app icon
  as a data URI, and at 4 MiB HostChannel disconnected and the window closed
  at once.
- `main.rs` is unchanged.

**Parity (rig `settingsshots`, WebKit `web-s7a9` against QML `qml-s7a10`):**

- **Geometry:**
  - Sidebar, title, group cards, row hairlines, knobs (centres within
    0.24 logical px), fills and the picker match.
  - Hairlines straddle device rows where a row's top falls on half a
    logical px; WebKit snaps them.
- **Text weight:** same face as WebKit (CSS 510 is Medium in WebKit's
  fontconfig buckets; advances match), but the renderer decides the weight:

  | Qt renderer | Ink against WebKit | Settings process |
  |---|---|---|
  | FreeType (`NativeRendering`) | +16–35 % | baseline |
  | Curves (`CurveRendering`) | +5–10 % | about +70 MiB PSS, +43 VRAM (≈0.4 MiB per text item) |
  | Distance fields (`QtRendering`) | within 1 % | as FreeType |

  Distance fields came out with LCD colour fringes until the host set
  grayscale.
- **Line boxes** (`UiText`): WebKit rounds ascent and descent to whole px,
  floors the half-leading, and truncates a computed `line-height` to whole
  px. With all three:
  - labels, hints, the title, the nav and the footnotes land on WebKit's
    device rows;
  - the 12 px captions' `normal` box is 14 (Qt's 14.3 made the outline row
    1 px taller);
  - the footnote's 11 × 1.45 lays out as 15 px lines.
- **Backgrounds under borders:** a Rectangle leaves its fill out from under a
  translucent border, where CSS paints the background under it. `Box` puts a
  border Rectangle over a fill Rectangle.
- **Backdrop panels:** WebKit composites `backdrop-filter` over black on
  the translucent window. Measured stand-ins:
  - the menu: opaque (37, 38, 41);
  - the tooltip: rgba(27, 27, 27, 0.88), from rgba(30, 30, 30, 0.72);
  - the picker (96 %) stays as is, within 2 levels.
- **Light glyphs:** the page's flexed SVGs shrank to their dot's content box
  (close 11, minimize 15, zoom 13), not their stated 16 px.
- **Disabled reset button:** a disabled Qt item still gets hover. The page's
  `pointer-events: none` meant no hover frame and no tooltip, so the button
  checks `enabled` itself.

**Memory** (rig `settings`, QML, release host; the dock's tree):

| Point | WebKit Settings (slice 6) | QML Settings |
|---|---|---|
| Before | 433 | 425 |
| Open | 757 (Settings 74 + web 225 + network 24) | 634–666 (Settings 206–225) |
| 10 s after close | 422 | 415–427 |

Standalone (no catalog), the window is 181–193 MiB PSS / 135–143 VRAM. Of
that, the bare window and sidebar are 131–134 / 106–110. With one group of
Appearance it is 164, with all four 181–185: most of the cost is per page
(shaders, glyph atlases, the fade layer), and rows add about 0.5 MiB each.
Stubbing the stepper, slider, changed dot or tooltip hook saved 2–8 MiB
each. The changed dot is now made only while its row differs.

**Lifecycle (rig `settingslife`, QML):** header drag 511,106 → 571,131;
right-edge resize 898 → 946; zoom to 1200 high (maximize 1) and back;
minimize, then Settings… restores it active; the close light leaves no
process; `config.json` keeps 946 × 988 and the reopen uses it; the host
SIGKILLed: the Settings process is gone 3 s later. Open → mapped 271–373 ms
(WebKit maps sooner, 135–182 ms, and fills in later; QML's first frame has
the content).

**Fixed on the way:** a slider press that never moved left WebKit's row
marked as editing (no `change` event), so a later reset did not show. The
QML row ends the edit on release.

**Live, release 86 (user, 2026-11-01):** "Startup is perfectly fine.
Appearance is right on point. Looks exactly the same." Two nits:

- The wordmark looked a little soft. Measured: edge contrast equal to WebKit's
  (within 1.3 %), same ink extent. Both draw it 28.5 device px tall half a px
  off the grid, so both resample its gradient letters. Snapping it to whole
  device px gained only 3–6 % contrast at a 2–3 % size change, so it keeps
  the page's geometry (release 87).
- The light glyphs sat off centre: as rastered SVGs, +0.6 to +0.85 device px
  right and low (coverage-weighted centre against the dot's). Release 87
  draws them as vector paths (QtQuick.Shapes, curve renderer) on the dot's
  exact centre: within 0.3 device px, closer than WebKit's (−0.2 to −0.4).
  Their half-black is the dot's colour at half value, opaque, so the close
  glyph's crossing strokes do not double up.

**Stage 1 review fixes — 2026-11-02 (package release 88):**

- Slider release and the idle commit keep the final draft before clearing
  `editing`: QML synchronously resynced the previous host echo there and
  committed it instead. The final draft stays displayed until the next echo;
  canonical updates still take over after release.
- A closing colour picker ends its drag and disables input before its
  130 ms exit animation. Escape's restore therefore survives a mouse release
  during that animation; ordinary drag releases still commit once.
- `OverlayLayer.qml` owns the window's dismissal catcher. A press on the
  active overlay's anchor dismisses and consumes the click, preventing the
  colour well from immediately reopening its picker. Other content clicks
  still pass through; header and resize presses remain consumed.
- `settings-controls-test` runs the actual QML controls and overlay layer
  through Qt Quick Test, included in CTest and the package checks. Nine
  interaction cases cover release and idle commits before a host echo, a
  later canonical clamp, well toggling and switching, outside dismissal in
  content/header/edge regions, Escape during a held colour drag, and normal
  drag commits. Before the fixes, four cases failed (the two slider paths,
  well toggling and Escape during drag); all pass afterward.
- Release build, Rust/frontend/Node tests, all eight native CTest suites,
  `scripts/stacks-run.sh --check`, and `makepkg -f -c --nodeps` pass. The
  package contains the extracted overlay component and excludes the tests.
- Installed-layout Wayland rig `qml-pkg88-fixes` (the extracted package,
  1.5 scale): picker/menu open and Escape, drag, edge resize, zoom/restore,
  minimize/activate and close/reopen pass; 946 × 988 is saved and restored.
  No Settings process remains after close or 3 s after killing the host.
  The three Settings instance logs have no QML binding/type errors (the
  rig's theme and portal warnings remain). Against `qml-pkg87`, the window's
  top/picker/menu crops differ at 27/25/31 physical pixels respectively,
  by at most one channel level.
- Live, release 88 (user, 2026-11-02): fixes verified ("Rest is perfect").
  A rapid double-click on a well opens then dismisses the picker before it
  necessarily paints a frame. Keep each click as an immediate toggle;
  animation-time input locking would delay ordinary interaction for this
  remote edge case.
- Remaining review flags: the inherited resize-idle timer can stop tracking
  a drag paused for over 300 ms; opening-size fitting uses the first screen.
  These and the deferred work below are outside this patch.

**Stage 2 — 2026-11-02 (package release 89): Layout, Behavior, Window
previews.**

- Code: `sections/LayoutSection.qml`, `BehaviorSection.qml` and
  `PreviewsSection.qml`, and a new `controls/LinkRow.qml` (with
  `assets/glyphs/link-chevron.svg`). `SettingsWindow.qml` maps section ids to
  their components and sends `dockmode` and `setpreviewsingle`, skipping an
  unchanged value as the page did.
- Messages, as the page sent them:
  - the Layout, Timing, Windows and Popup size resets commit their fields'
    baseline values as one patch;
  - the visibility rows preview and commit the whole `visibility` object with
    their field replaced (an adapter channel in the section), merged into
    the host's object rather than the row's draft;
  - the Dock reset commits `launch_animation` only when it differs, and sends
    `dockmode` only when the mode differs;
  - Dock style and Single-window previews are rows without a channel: their
    commit, the changed dot's restore included, goes out as the page's
    message.
- Tests: `tests/tst_SettingsSections.qml`, 13 cases in the same
  `settings-controls-test` (24 in all), on a recording channel. They cover
  whole-object visibility commits, which visibility rows each mode shows,
  each group reset's patch, Dock style as a message, Layout's coupled
  indicator ranges collapsing, the single-window toggle and reset, and the
  link's navigation. A JS object passed to `createObject` reads back from
  its `var` property as a copy, so the tests keep their own reference to
  the log.
- Parity (rig `settingspages`; WebKit `web-s7p2`/`web-s7p3`, QML
  `qml-s7p2`/`qml-s7p3`):
  - Eleven states: Layout top, ghost tooltip and bottom; Behavior top,
    pop-up hover, menu and bottom; Window previews top, link hover and after
    the link; Appearance at its end. 1.5–2.8 % of the pane's pixels differ by
    more than 8 levels, the stage-1 level (Appearance top: 2.7 %): knob
    edges, text antialiasing, the card edge's half-pixel snap.
  - Fixed: a pop-up button wider than its 110 px minimum ("Dodge windows")
    came out 0.9 px wider than WebKit's. QML rounded the label up to a whole
    px; WebKit sizes it in its 1/64 px layout units. The edge pixel now
    reads 57 levels against WebKit's 55 (it was 38).
  - The link row's hover tint matches (median (38, 38, 39) in both). Its
    chevron lands on the CSS box's centre (841.5 device px); WebKit's sits
    0.7 device px lower. A vector path measured the same as the raster, so
    the raster stays.
  - Scroll end: WebKit keeps `scrollTop` in whole CSS px (10.7 reads back as
    10 in a WebKitGTK 2.52 probe of the built page). The page's 16 % wheel
    lerp then truncates to nothing once about 6 px remain: it stalls at 166
    of 172 on Behavior and keeps spinning no-op frames. QML reaches the true
    end, so its bottom shots sit 6 px (9 device px) higher on Behavior and
    Appearance. User decision: keep the true end.
- End to end (rig `settingsedits`: WebKit `web-s7e1`, QML `qml-s7e1`, package
  `qml-pkg89`). Twelve actions give the same saved-config sequence in all
  three runs: the Behavior mode menu and the visibility reset, the Dock
  style menu and its reset, Current desktop only and its reset,
  Single-window previews and its reset, a stepper step and the Popup size
  reset, and the Icons reset.
- Memory (memprobe, standalone, opening on each section, two runs each):

  | Opening section | PSS (MiB) | VRAM (MiB) |
  |---|---|---|
  | Appearance | 138–169 | 133–137 |
  | Layout | 120–121 | 116–118 |
  | Behavior | 120–121 | 129–131 |
  | Window previews | 118–119 | 116–118 |

- Installed layout (`qml-pkg89`, the extracted package): pages, edits and
  lifecycle pass, the Settings logs have no QML warnings, and the shots
  equal the checkout run's within one level.
- User decision: keyboard focus rings, Tab order and keyboard scrolling land
  in one pass for every section, after stage 4 and before QML becomes the
  default.
- Live, release 89 (user, 2026-11-02): verified, no nits.

**Stage 2 review fixes — 2026-11-02 (package release 90):**

- A group reset cancels its rows' unfinished edits, including rows inside a
  nested column such as `PlateRows`. `FormRow.cancelEdit` is the shared
  notification; `SliderRow` stops its idle timer, drops typed text and
  resyncs. Changed-dot restores cancel their own row too. The channel's
  queued-preview cancellation alone did not stop a row committing its old
  draft 220 ms after a reset. Other groups' unfinished edits stay active.
- Slider release and idle commits bound the final draft against the current
  range. Indicator size can shrink the offset's maximum while its edit is
  pending, including collapsing it to zero. Rows also resync on a new source
  object after editing, so an echo that normalizes to the same canonical
  number (60.4 → 60 when the previous value was 60) replaces the draft.
- Visibility rows use the standard `path: ["visibility"]` and send sparse
  nested patches. Rust already accepts these. This supersedes the stage 2
  whole-object adapter, which copied unrelated fields from a stale snapshot
  and could undo an independent edit before its echo arrived. The group's
  reset still restores its complete baseline object.
- `tests/tst_SettingsEdits.qml` exercises the real sections and patch channel
  with a controllable frame clock and canonical echoes. Eleven cases cover
  group resets by click and by signal, per-row restores, keeping another
  group's edit, smaller/collapsed indicator bounds, an unchanged numeric
  echo, and independent visibility commits/coalesced previews before their
  echoes. Ten failed before the fixes; all pass afterward. The Settings
  suite now has 31 interaction cases (37 reported passes including each
  test case's setup and teardown).
- Release build, Rust/frontend/Node tests, all eight native CTest suites,
  `scripts/stacks-run.sh --check`, and `makepkg -f -c --nodeps` pass. The
  extracted package's controls and Behavior section match the working tree;
  the QML test fixtures are excluded from the package.
- Installed-layout Wayland rig `qml-pkg90-fixes`, at 1.5 scale: Appearance
  picker/menu, stage 2 pages, saved edits and lifecycle pass. All 12 recorded
  config states equal `qml-pkg89`. Drag, edge resize, zoom/restore,
  minimize/activate, close/reopen at 946 × 988 and host-kill teardown pass;
  no Settings process survives close or 3 s after killing the host. All five
  Settings instance logs have no QML binding/type errors (the rig's theme
  and portal warnings remain). Six Layout/Behavior/Previews window crops
  differ from release 89 at 15–52 physical pixels each, by at most one
  channel level.
- Live, release 90 (user, 2026-11-02): verified ("perfect").

**Stage 3 — 2026-11-02 (package release 91): Files and menus, Stacks.**

- Code: `sections/FilesSection.qml` and `StacksSection.qml`; new controls
  `TextField` (the field fill, inset shadow, optional magnifier, placeholder,
  and the accent border with its 3 px ring on focus, which a click shows
  too), `PushButton` and `AppRuleRow`; `GroupBlock.note` (the rule count in
  place of a reset); `lib/stack-settings.mjs` (ported with its tests) and
  `lib/recent-rules.mjs`, tested in `stacks/settings-pages.test.mjs`.
  `SettingsWindow.qml` sends `recentoverride`.
- Messages, as the page sent them:
  - Recent files and Context menus read their rows under the patch keys
    with the page's defaults (Recent Files, media and places on unless
    false, arrows off unless true); each reset commits that baseline object.
  - A rule's pop-up sends `recentoverride` with `enabled` true, false or
    null (Automatic); Add or Enter sends a trimmed custom id as true and
    clears both fields; a blank id sends nothing.
  - Stacks' groups reset by target (`grid`, `thumbnails`, `video`, `fan`,
    `new_pins`, `cache`). Match dock plate is on while the Grid has no glass
    and commits `grid.match_plate`; the Grid glass rows compare against the
    baseline's glass, else the baseline plate. Size limit maps no limit to
    null.
- The rule rows are made again only when the set of apps changes. An echo
  updates them in place, and the search hides rows rather than remaking
  them. Each row decodes its icon once.
- Quickshell resolves a shell's imports only inside its directory: an import
  of the dock's `folder-menu.mjs` loaded as `qrc:/qs-blackhole`, and the
  window never opened (the plain QML test engine allowed it). The sort list
  is repeated, a node test keeps it equal to the dock's, and another node
  test fails on any relative import that leaves `stacks/ui/settings/`.
- Tests: `tests/tst_SettingsFilesStacks.qml`, 10 cases on a recording channel:
  the rows' commits and resets with missing-field defaults, the rule list
  (catalog plus rule-only ids, sorted by name using QV4's `localeCompare`),
  the search and its empty row, rule choices
  and Add, rows kept across echoes, Match dock plate and the glass rows,
  selection rows, Size limit, every reset target, and the cache hint
  ("1,024"). The Settings suite reports 49 passes.
- **Icons.** The catalog carried each app's icon file as a data URL. In the
  memprobe (20 real icons, 4.4 MiB of data URLs), Settings opened on Files
  measured:

  | Icons sent as | PSS (MiB) |
  |---|---|
  | the icon files as data URLs | 264–274 |
  | the dock's 512 px master files | 176–186 |
  | rasters at 64 px, SVGs as they were | 205–226 |
  | the 9 SVGs alone, as they were | 203–221 |
  | no icons | 143–168 |

  Qt SVG's renders of real app icons cost about 50 MiB by themselves, and
  large PNGs most of the rest; `cache: false` saved about 10, and
  synchronous or file-URL loading changed little. The host now rasterises each
  icon for the QML window (`src/settings_icons.rs`, reusing
  `dock_icons.rs`'s gdk-pixbuf decode): a square PNG of at most 64 px, made
  off the GTK thread and kept in memory for the host's life. 4.4 MiB of data
  URLs become 114 KiB: 170 ms the first time, 2.7 ms after. The WebKit page
  still gets the files.
- Rule icons decode at the tile's size in device pixels: decoded at 20 they
  were upscaled ×1.5 and soft. Drawn one texel per device pixel, they sample
  nearest, so they stay sharp where a row puts the tile on half a device
  pixel (WebKit snaps it). Their ink centres sit within 0.6 device px of
  WebKit's.
- Parity (rig `settingsfiles`; WebKit `web-s7f1`/`web-s7f2`, QML `qml-s7f5`):
  - Thirteen states: Files top, search typed (focus ring), no match, a
    rule's menu, a rule on, a custom id added, Files bottom; Stacks top, its
    menu, matched, after the Grid reset, bottom and mid. 1.7–2.9 % of the
    pane's pixels differ by more than 8 levels; the bottoms differ by the
    scroll-end stall (user decision, stage 2).
  - Measured residue, as in stages 1–2: the Add label sits 0.4 device px
    right inside an identical button; field and card borders cover 1.5
    device rows where WebKit snaps them to 1; the outline photos resample
    differently.
- End to end (rig `settingsfiles`): eleven saved-config states agree between
  WebKit and QML: a rule on and back to Automatic, a custom id by Enter, the
  Recent Files toggle and reset, the arrows toggle and the menus reset, Match
  dock plate off and on, and the Grid reset.
- Memory, rig, the Settings process tree with the real catalog:

  | Page | WebKit PSS / VRAM | QML before slimming | QML |
  |---|---|---|---|
  | Appearance | 299 / 403 | 180 / 133 | 180 / 133 |
  | Files and menus | 335 / 406 | 217 / 117 | 192 / 119 |
  | Stacks | 350 / 560 | 228 / 121 | 188 / 121 |

- Release build, Rust (two new `settings_icons` tests)/frontend/Node tests,
  the eight native CTest suites, `scripts/stacks-run.sh --check` and
  `makepkg -f -c --nodeps` pass; the package carries the new files and no
  tests. Installed-layout rig `qml-pkg91`: the Files/Stacks states and both
  stages' saved-config sequences equal WebKit's, the lifecycle passes (946 ×
  988 kept, nothing left 3 s after killing the host), the Settings logs
  have no QML warnings, and the shots equal the checkout run's except the
  sidebar's Layout dot (that run had reset Icons first). Memory there:
  Appearance 168, Files 178, Stacks 177 MiB PSS.
- Live, release 91 (user, 2026-11-02): verified ("Right on point").

**Stage 3 review fixes — 2026-11-03 (package release 92):**

- When Match dock plate hides the Grid's own glass rows, they cancel their
  unfinished edits through the existing `cancelEdit` contract. A stepper's
  old 220 ms timer could otherwise overwrite the fresh plate copy after a
  quick on/off toggle. Only the glass rows cancel; other groups' edits stay
  active.
- The native Settings test runner pins `QLocale` to English/United States
  before creating the QML engine. The rule-order assertion had assumed that
  locale's ordering of "kitty" and "Konsole"; under `C.UTF-8`, the required
  check failed. Rule assertions find applications by id. Production Settings
  keeps the user's locale and its existing `localeCompare` ordering.
- `src/settings_icons/worker.rs` owns one shared decoder for the host, with at
  most one active catalogue and one queued replacement. New requests cancel
  the active catalogue and replace queued work immediately. Each Settings
  view holds a request guard, dropped on replacement, close or destruction;
  the generation check still guards delivery. Cancellation stops before the
  next icon; an in-progress gdk-pixbuf decode finishes and its rendering stays
  cached. No decoder runs on the GTK thread.
- Four canonical-echo QML regressions cover returning to matching and making
  a fresh copy, with a preview either sent or still queued, while a Fan edit
  remains pending. All four failed before the fix; the Settings suite now
  reports 53 passes under both `C.UTF-8` and `en_US.UTF-8`. Three coordinated
  worker tests cover replacing pending work while decoding is blocked,
  cancellation during the final decode, and cancelling a queued request;
  another checks that the icon walker stops after the current icon.
- Release build, Rust/frontend/Node tests, all eight native CTest suites,
  `scripts/stacks-run.sh --check` and `makepkg -f -c --nodeps` pass. The package
  carries the fixed glass rows and excludes the QML test fixtures.
- Installed-layout Wayland rig `qml-pkg92-fixes` (1.5 scale, `C.UTF-8`): all
  eleven Files/Stacks saved-config states equal release 91. Drag, edge resize,
  vertical zoom/restore, minimize/activate, close/reopen at 946 × 988 and
  host-kill teardown pass; nothing remains after close or 3 s after killing
  the host. The reference-locale run `qml-pkg92-en` (`en_US.UTF-8`) matches all
  eleven states too. Its thirteen pane crops preserve the release 91 layout:
  Files has at most 138 pixels differing by more than 8 levels (bottom),
  search/no-match differ by at most one level, and Stacks by at most two.
  All four Settings instance logs have no QML binding/type errors. The idle
  decoder thread is intentionally shared across window opens; cancellation
  of a blocked decode is checked by the coordinated Rust tests, not the rig.

**Decoder panic guard — 2026-11-03 (package release 93):** the shared decoder
lives as long as the host, so a panic while decoding one catalogue would have
ended its thread and left every later catalogue waiting (Files without app
rows until the host restarted). The worker now catches a panic in
`process`, logs it and drops that catalogue, whose window keeps the one it
had; the next request decodes normally. A worker test covers it. Installed
layout `qml-pkg93`: the eleven saved-config states equal WebKit's and the
shots equal release 91's. User-verified.

**Stage 4 — 2026-11-03 (package release 94): Presets, Advanced, Updates.**

- User decisions (2026-11-03, recommendations taken):
  - Dates follow the user's time format (LC_TIME). WebKit printed US dates
    whatever LC_TIME said (`navigator.language` en-US with LC_TIME=en_IN,
    WebKitGTK probe), so the QML page differs there on purpose: "Saved
    7 Sept", "built 3 Nov, 06:32".
  - The About footnote reads "Rust · Qt Quick · GTK4.", and the host reports
    `frontend qml` while the QML Settings is the one in use
    (`settings_view::qml_requested`).
  - Advanced is rewritten in plain terms (the user: it read like internal
    mumbo-jumbo). Maintenance keeps Reload Dock UI, Restart Surfboard and
    Copy Diagnostics; one Status group shows the blur preview, blur saved to
    KWin and the window preview helper, with the reapply-blur ghost button.
    Surface contract, the surface-mask row, the revision footnote and the
    duplicate Re-synchronize button are gone; Copy Diagnostics still copies
    every raw value, key for key as the page did.
- Code: `sections/PresetsSection.qml`, `AdvancedSection.qml`,
  `UpdatesSection.qml`; controls `ActionRow` (the 48 px two-line row with
  trailing controls, an optional mark column and the active tint),
  `RowButton` (the 26 px push button with an icon), `IconButton`,
  `DetailRow`; `GroupBlock` gains a count, header actions, `hasReset`, a
  rich-text footnote and a trailer (the notice line); `PushButton` takes a
  padding and ellipsizes in a narrow cell; `TextField.maximumLength`.
  `lib/dates.mjs`, `preset-label.mjs`, `updates.mjs` and `diagnostics.mjs`,
  tested in `stacks/settings-presets.test.mjs` and
  `settings-maintenance.test.mjs`. Every action is a page message, as the
  page sent it. The clipboard is Quickshell's (`Quickshell.clipboardText`,
  read back to tell Copied from Copy Failed); the rig's `wl-paste` got the
  diagnostics (2,355 bytes) and the command from both frontends.
- Assets: the app icon at 3x (228 px, area-averaged from the 1024 px
  master), its shadow pre-rendered from its alpha (rig
  `settingsqml/tools/hero.py`) and five icon variants (green and blue
  checks, the red trash, the reapply glyph). WebKit's `drop-shadow()` uses
  the third length as the Gaussian's standard deviation, not half of it:
  that reading fits its render within 2 levels (mean 0.26), the box-shadow
  reading misses by up to 18. The shadow ships at 1.5x: the 3x file,
  decoded and scaled at run time, kept about 20 MiB in the process (the
  icon's own scaled decode measured within noise). The install copies
  `*.png` now.
- Found on the way:
  - Qt rounds font sizes to whole px: `pointSize: 7.875` lays out at 11 px
    (`fontInfo.pixelSize`). The footnote's 10.5 px mono run came out 4.7 %
    wider than WebKit's and broke lines early; it is 10 px with 0.3 px letter
    spacing, the same 6.3 px advance (170.02 against 170.10 px). Stage 1's
    11.5 px hex field lays out at 12 px for the same reason (user-verified
    as it is; unchanged).
  - Qt rich text with a CSS line height puts a fixed line's whole leading
    above the glyphs, plain text half of it; `UiText` moves rich text up by
    the other half. A line holding the mono run sits 0.25 px higher than
    WebKit's (offscreen at 4x), inside the accepted residue.
  - A JS array passed to a `var` property through `createObject` reads back
    array-like (`Array.isArray` false): the preset names iterate by length.
  - A Behavior's duration bound to the same flag as its value can update
    after the fade has started (the dot and check swapped durations); the
    fades time by `Behavior.targetValue`.
  - An item shown while `visibleChildren.length > 0` never shows: an
    invisible parent hides its children. The trailer has an explicit
    `trailerShown`.
- Parity (rig `settingsstage4`, WebKit `web-st4c`, QML `qml-st4c`):
  - Presets top, typed name with the focus ring, Include pins on, the
    danger hover and after the edits: 3.0–3.1 % of the pane's pixels differ
    by more than 8 levels; Updates top and Copied: 2.3 % (stages 1–3:
    1.5–2.9 %). The ends differ by the scroll-end stall (user decision);
    Advanced differs by design. Text differs only where decided (dates,
    `frontend qml`).
- End to end (same run pair): nine saved states (`active_preset` and the
  presets folder) agree: a save by Enter, Load, Export… with pins through
  the portal chooser, Import preset… through the chooser and the import card
  (merge), a delete through the confirmation card, a save by the button,
  Restore defaults and the rescan. The portal chooser and the dialog card
  each come up active above Settings, and Settings is active again after
  each; Reload Dock UI respawns the dock surface with Settings open. The
  About buttons reach a rig URL handler with the three URLs. Restart
  Surfboard (rig `settingsrestart`, a stand-in `systemctl` that SIGTERMs the
  host and its children as the unit's control-group stop does): the host
  runs `systemctl --user --no-block restart surfboard.service`, the Settings
  process ends with it, no core dumps, and its log has only the rig's theme
  and portal warnings, as do all four QML Settings logs of these runs.
- Memory:

  | Page | Rig, Settings tree (PSS / VRAM MiB) | WebKit, same run pair | Standalone PSS |
  |---|---|---|---|
  | Presets | 197 / 127 | 297 / 394 | 150 |
  | Advanced | 194 / 123 | 302 / 464 | 136–150 |
  | Updates | 203 / 112 | 309 / 534 | 148–150 |

- Rig fix: services the rig's private bus activated had no
  `WAYLAND_DISPLAY`, so `xdg-desktop-portal-kde` fell back to `wayland-0`,
  the user's session. The first stage 4 run's file choosers opened on the
  real desktop, and 149 portal backends (and 149 `ksecretd`) had piled up
  since 2026-10-31. `parity/session.sh` now sets the rig bus's activation
  environment, and `bus-cleanup.sh` ends the bus's processes when the
  session stops. The 149 portal backends were ended with the user's OK.
- First-pass checklist, scenarios checked:
  1. Local state against interruptions (tests): the typed name and Include
     pins survive echoes (a new list, a new baseline, a notice) and start
     empty and off on a page made again (a section switch or a reopen, as
     the page's component). The notice fades with its text, comes back with
     a new one mid-fade, and a page made again shows one that is still live
     (host state, 9 s). Copied, Copy Failed and Copy Command restart their
     timers on a repeat, a failed copy never says Copied, and destroying the
     page with a timer running is clean. Checking for updates ends on any
     fresh status, an equal one included, and with no answer stays until the
     page is made again, as the page did. These pages have no group resets,
     changed-dot restores or hidden rows.
  2. No channel drafts here; preset rows are kept across echoes (test).
  3. Only page messages; nothing resends the config.
  4. Tooltips only; they hide when their item goes.
  5. Dialog results and notices reach the open window and are dropped once
     Settings is closed (host, unchanged); an updates answer for a closed
     window writes to a closed pipe and is dropped.
  6. Date code takes its words as data: node tests in three time zones,
     one across a DST change; the QML suite (71 passes) under `C.UTF-8`,
     `en_US.UTF-8` and `TZ=America/New_York`.
  7. The import guard passes; the icon and shadow live in `assets/`.
  8. Memory above.
  9. The diff re-read: a group with header actions still showed its reset
     unless told not to (now hidden whenever it has actions), and a
     completion hook with a wrong comment was dropped.
- Checks: `cargo test --release`, `cargo build --release`, node (249),
  CTest 8/8, the Settings suite, `scripts/stacks-run.sh --check`, frontend
  (23), and `makepkg -f -c --nodeps` (its check runs CTest; the package
  carries the new files and no QML tests).
- Installed layout (`qml-pkg94`, the extracted package): the nine saved
  states equal the checkout run's, the dialogs come up active and hand
  focus back the same way, both copies and the three links work, and the
  lifecycle passes (946 × 988 kept, nothing left after close or 3 s after
  killing the host). The pane shots equal the checkout's within one level
  except the build stamp and the notice's temporary path. Memory there:
  Presets 189, Advanced 180, Updates 190 MiB PSS. The three Settings logs
  have only the rig's theme and portal warnings.

- Live, release 94 (user, 2026-11-03): verified ("works flawlessly so
  far"), with two nits, fixed in release 95.

**Release 95 — 2026-11-03 (user nits on release 94):**

- Row text sat high (user: "they don't look centered, especially in
  Presets"). Measured in the rig: QML's text lands on WebKit's device rows
  exactly, so this is the page's own centring. Rows centre their line
  boxes, and SF Pro's tall descent leaves the glyph band (label cap top to
  last baseline) 0.6–0.8 logical px above the row's centre on every page
  (Include pins: 1.25 device px). `Style.rowTextNudge` moves row text down
  by that much in whole device px (1 at 1.5, so glyphs keep their phase):
  FormRow (every slider, toggle, pop-up, colour, outline and link row),
  ActionRow, DetailRow's label and hint, AppRuleRow. The changed dot moves
  with its label; controls, marks and status lights stay on the row's
  centre; DetailRow's right-hand detail already centres in its 15 px box.
  Rig `qml-nudge1` against the release 94 runs: every measured line on
  Appearance, Layout, Behavior, Window previews, Files, Stacks, Presets,
  Advanced and Updates moved exactly one device row, and Include pins'
  band now sits 0.25 device px off centre. A deliberate departure from
  WebKit.
- Changed dots faded in on every page open (pre-existing since stage 1):
  each dot is made as its row differs and always faded in from 0. The page
  drew dots present at mount without a transition. `ChangedDot.fadeIn` is
  now false for dots made with their row (FormRow and AppRuleRow set
  `settled` at completion; rule and preset rows made later, when the
  catalogue lands, count as made with their page). The sidebar's dots
  appear at once with the first snapshot and fade after that. Their fade
  durations were bound to the same flag as their opacity, so they could swap
  (seen in stage 4); they now time by `Behavior.targetValue`.
- Tests: `tests/tst_SettingsDots.qml`, 4 cases (a page made with changes,
  rule rows made later, the sidebar's first snapshot, the text nudge); all
  four failed on release 94's controls. The Settings suite reports 77
  passes under `C.UTF-8` and `en_US.UTF-8`.
- Package release 95, installed layout (`qml-pkg95`): the stage 4 flow's
  nine saved states, dialogs, copies and links equal release 94's, the
  lifecycle passes, the Settings logs are clean, and the text sits one
  device row lower than release 94's.
- Live, release 95 (user, 2026-11-03): verified ("Perfect"). Committed with
  stage 4; the 149 leftover rig `ksecretd` processes were ended too.

**Stage 4 review fixes — 2026-11-03 (package release 96):**

- `UiText` defaults to `Text.PlainText`. Legal preset names such as
  `Work<br>Night` were interpreted as markup in the saved row and current
  baseline; names, paths and status messages now display literally. The
  formatted presets-folder footnote still opts into rich text explicitly,
  and Load/Save still send the original, unescaped preset name to the host.
- A failed Copy Command retry stops the feedback timer and clears the old
  success label and icon. Previously, a success followed by a failed copy
  inside 1.6 s still said Copied. A later success starts its usual interval.
- Three preset regressions compare the baseline and saved labels' layout
  dimensions with explicit plain text (line breaks, formatting tags and an
  entity), and check Load/Save names. The rich footnote is checked too. A
  copy regression exercises success, failure, then success and expiry. All
  four new cases failed before the fixes; the Settings suite now reports 81
  passes under `C.UTF-8` and `en_US.UTF-8` with `TZ=America/New_York`.
- Release build, Rust/frontend/Node tests, all eight native CTest suites,
  `scripts/stacks-run.sh --check` and `makepkg -f -c --nodeps` pass. The
  extracted package includes both fixes and excludes the QML test fixtures.
- Installed-layout Wayland rig `qml-pkg96-fixes` (1.5 scale): all nine preset
  states equal release 95, the export/import choosers and import/delete cards
  take focus and return it to Settings, both copy actions reach the clipboard,
  and the three About URLs match. Drag, resize, zoom/restore, minimize,
  close/reopen at 946 × 988 and host-kill teardown pass; nothing remains after
  close or 3 s after killing the host. The Presets top/typed/Include pins
  upper-pane crops differ from release 95 by at most two channel levels;
  all three Settings logs have no QML binding/type errors. Markup names and
  clipboard rejection are covered by the QML regressions; the rig exercises
  the normal preset and clipboard flow.

**Keyboard pass — 2026-11-03 (package release 97):**

The WebKit page's keyboard behaviour was incidental. Tab followed DOM
order. `button:focus { outline: none }` hid the focus on push, row, icon and
reset buttons and on the link row. Pop-up menu items were reachable only at
the document's end, without arrow keys. This pass designs the keyboard
behaviour rather than matching that.

- User decisions (2026-11-03, all recommendations):
  - The sidebar is one Tab stop; Up/Down and Home/End switch the section at
    once (macOS System Settings).
  - Every focusable control gets a ring, including the buttons WebKit left
    without one.
  - The traffic lights are not Tab stops.
  - In a text field with text, Escape clears it; a second Escape, or Escape
    elsewhere, closes the window.
- Rings show only after a key, like the page's `:focus-visible`, and the
  next pointer press hides them. Text, value and hex fields keep their ring
  on click (`:focus-within`), as before. `controls/FocusRing.qml` draws the
  page's `0 0 0 3px var(--accent-soft)` halo through `BoxShadow`: 3.5 px
  around switches and slider knobs, as their CSS has it. The page's
  per-control variants are kept:
  - the well's accent border;
  - the outline thumbnail's 2 px accent;
  - the picker field's 16 % hairline;
  - the preset swatch's soft ring in place of its dark one;
  - the hue thumb losing its drop shadow;
  - the link row's ring inside the row's tint shape.
- `KeyFocus.qml` (singleton) and `FocusKeeper.qml` (the window's topmost
  item):
  - Tab and Shift+Tab are window `Shortcut`s, so they run before the focused
    item gets the key. Qt would otherwise handle Tab inside any
    `activeFocusOnTab` item, unseen.
  - `KeyFocus.tab()` walks Qt's focus chain (`nextItemInFocusChain`). It
    keeps to an open picker (`keyScope`), does nothing while a menu is
    open, skips the children of a focused non-stop (a Loader), selects a
    text field's text, and announces the item so the column reveals it.
  - A press catcher (a `MouseArea` that refuses every press) hides the
    rings and passes the press on.
- Measured Qt behaviour (offscreen probe):
  - a disabled focused item hands focus to its focus scope: the window's
    content item, or the page's Loader;
  - a destroyed one hands it to its Loader;
  - a hidden one keeps it.

  Focus that falls to an enclosing non-stop goes to the shell, so Escape and
  the scroll keys still work, and Tab continues after the item that lost
  it. Activation ignores hidden or disabled items. The `Shift+Tab` sequence
  matches Shift+Tab; `Backtab` does not.
- Keys:
  - Space, Return and Enter press buttons and toggles (not on auto-repeat).
  - Sliders: the arrows step, Page Up/Down move a tenth of the range, and
    Home/End go to the ends. Each key previews and commits at once, as
    WebKit's `input` and `change` do, so Escape-closing right after a step
    loses nothing.
  - Value fields: Up/Down step like the chevrons. Return settles and keeps
    the field with its text selected (WebKit blurred it). Escape cancels a
    typed text or an uncommitted step, and otherwise goes on to close.
  - Text fields: Up/Down go to the text's start and end.
  - Pop-up buttons: Space, Return, Up or Down opens the menu. The menu takes
    every key while open: Up/Down and Home/End move the highlight, typing
    selects by label (one letter repeated cycles), Return or Space chooses,
    and Escape closes. Closing hands focus back to the button.
  - Colour wells: Space or Return opens the picker with its field focused.
    Return on the field or hue closes and commits. The hue takes the range
    keys and commits each one. Space on a preset applies it. Escape
    restores, and focus returns to the well.
  - Outline style is a radio group: the chosen thumbnail is the only Tab
    stop, and the arrows choose the other one.
- Column keys (`lib/keyboard.mjs`) go through the wheel's lerp: Up/Down
  move 40 px, Page Up/Down and Space/Shift+Space move 0.875 of the view,
  plus Home/End. They come from any control that leaves the key alone, the
  sidebar or nothing focused; none run while an overlay is open. A control
  reached by Tab is scrolled clear of the 44 px fades. Within a fade's
  width of either end, it scrolls to that end.
- Found during design: tabbing through a value field committed its draft
  on leaving (as WebKit's blur did). The draft can be stale while focused,
  since echoes don't resync then. A focus that typed nothing and has no step
  pending now commits nothing.
- Tests:
  - `tests/tst_SettingsKeyboard.qml`, 19 cases on the window's shell
    (sidebar, pane, overlay layer, `FocusKeeper`) with a recording channel;
  - `stacks/settings-keyboard.test.mjs`, 5 cases (scroll steps, reveal,
    range keys, list steps, type-select).

  The Settings suite reports 100 passes under `C.UTF-8` and `en_US.UTF-8`
  (CTest with `TZ=America/New_York`), in 28.7 s; its CTest timeout went from
  30 to 60 s.
- Memory, same session, the same release binary on HEAD's QML and on this
  pass's (scratch trees; rig README), `settingsfiles` per-page PSS, in MiB:

  | QML | Appearance | Files | Stacks |
  |---|---|---|---|
  | HEAD, 3 runs | 200, 200, 204 | 207, 210, 212 | 207, 207, 211 |
  | rings always made, 2 runs | 205, 204 | 216, 212 | 214, 211 |
  | rings made when shown, 2 runs | 205, 201 | 211, 212 | 212, 210 |

  HEAD's own runs spread by 4–5 MiB. The always-made rings, about a hundred
  idle `ShaderEffect`s per page, cost roughly 3–4 MiB, so `FocusRing` now
  makes its shadow in a Loader only while shown. That costs +2–3 MiB, within
  noise. The saved-config sequences of all seven runs are equal.
- Wayland rig `qml-keys2`, repeated with the lazy rings as `qml-keys3`
  (checkout, 1.5 scale, KWin fake-input key events, new `settingskeys`
  step). The two runs' shots differ by at most two levels:
  - Tab rings the sidebar, and Down switches to Layout.
  - The enabled Icons reset is the first page stop; the knob, button, menu,
    well, hue and preset rings render.
  - Up on the slider (step `field-up`) committed `icon_size`; Right landed
    on the reset. The review below corrects the missed field coverage.
    Page Down on a slider pages its value.
  - The Behavior mode menu opens on Space, moves on Down, closes on Escape
    (config unchanged) and chooses on Return (`auto_hide`, then back).
  - End/Home scroll Appearance; a press hides the ring and Tab brings it
    back.
  - Escape with nothing to cancel closes the window, and nothing remains.
  - The Settings log has only the theme warnings.
- Package release 97 (`makepkg -f -c --nodeps`; CTest's eight suites pass
  with `TZ=America/New_York`). The extracted package has the new files and
  no QML tests. Installed-layout rig `qml-pkg97-keys`: the same saved-config
  sequence as `qml-keys3`. The shots are equal within two levels, except the
  overlay scrollbar caught mid-fade after End/Home (up to 8 levels, at the
  window's right edge).
- Live, release 97 (user, 2026-11-03): verified, every behaviour as
  expected.

**Release 98 — 2026-11-03 (user nit on release 97):**

- The picker's preset rings were hard to notice in the accent halo. Each
  preset now rings in its own colour at the same alpha (22 %). In the rig,
  black and graphite came out nearly invisible: a dark tint over the dark
  panel, which more alpha would not fix. Those two ring in white instead (user
  decision, 2026-11-03), using the rule the selection mark already used.
  `FocusRing` takes a `color` (default: the accent).
- Rig `qml-keys5`: rings on the white, graphite, black, red, blue and pink
  presets, all visible. The Settings suite gives 100 passes, with the
  preset ring colours asserted. Package release 98, installed layout
  (`qml-pkg98-keys`): the same saved-config sequence, and preset crops
  identical to the checkout's.
- Live, release 98 (user, 2026-11-03): verified ("perfect"), no opacity
  bump needed.

**Keyboard review fixes — 2026-11-03 (package release 99):**

- A value field starts editing on a change, not on focus. An untouched field
  adopts canonical echoes, so Up/Down after a delayed reset steps from the
  reset value rather than the old draft. Each edit captures its opening value
  for Escape: the host echoes live previews too, so its latest value cannot
  serve as the rollback value. Return or the idle commit ends that edit; a
  later edit gets a fresh opening value, even while the field keeps focus.
- Empty and incomplete numeric text counts as an edit without sending an
  invalid preview. Escape cancels it before another Escape can close the
  window. Return or blur on invalid text also restores the opening value,
  including undoing earlier valid previews. Typing after a keyboard step
  stops its idle timer so it cannot commit partway through typing.
- Opening a menu or picker announces its anchor before placement. The pane
  completes any pending reveal scroll first; the remaining animation can no
  longer dismiss the newly opened overlay or move its anchor afterward.
  User scrolling still dismisses overlays.
- The real sections and patch channel add canonical-echo regressions for a
  delayed reset, queued and echoed steps/typing, multiple steps, invalid
  text, new edits after Return/idle, and typing over a pending step. The
  keyboard shell checks immediate opening during reveal for both menus and
  pickers, their revealed anchors, and subsequent wheel dismissal. The
  recording-only shell remakes its page between tests so drafts do not leak
  across cases. All six original review reproductions now pass; the integrated
  suite adds 16 cases and reports 116 passes under `C.UTF-8` and
  `en_US.UTF-8` (the latter with `TZ=America/New_York`).
- Corrected the external parity rig's `settingskeys` sequence: the enabled
  Icons reset has its own `sk-reset` stop, then `sk-slider` and `sk-field`
  reach the range and number field respectively. Previously, Right targeted
  reset and did nothing; the step labelled `field-up` actually exercised the
  range. That invalidates the old runs' number-field evidence, while their
  menu, picker and ring evidence still stands. The driver now checks saved
  values and window counts: Right must increment, a number-field Up/Escape
  must cancel, a settled Up must increment, and empty/incomplete edits must
  consume Escape. These behaviors also distinguish the two focused controls.
- Checkout Wayland rig `qml-keyboard-review-fixes1` (1.5 scale): icon size
  58 → 59 on the range, remains 59 after a canceled field step, then 60 after
  a settled step; both invalid edits keep the window open. The shots show
  the correct range and field rings. Menu choice/cancel, picker Tab/rings,
  column scrolling and close pass; no Settings process remains after close.
  Delayed reset echoes and opening during reveal use controlled offscreen
  timing in the regressions above.
- Native build, all eight CTest suites, Node tests and
  `scripts/stacks-run.sh --check` pass. `makepkg -f -c --nodeps` passes with
  the release Rust/frontend/Node/native checks. The extracted release 99
  package matches all five changed runtime QML files and excludes QML tests.
- Installed-layout Wayland rig `qml-pkg99-keyboard-fixes`: all ten recorded
  keyboard states match the checkout run, including the actual number-field
  cancellation and invalid edits. Both drivers exit successfully, and no
  Settings process remains after close.

**Keyboard review nits — 2026-11-04 (folded into release 99):**

- Overlay opens carry their input source explicitly. Keyboard opens finish
  the reveal before placement; pointer opens stop a wheel glide at its current
  offset, keeping the button under the pointer. Both menu and picker have
  regression coverage, alongside the existing keyboard-reveal checks.
- An untouched value field keeps full selection when an echo changes its
  text, including a value that grows in length. An existing partial selection
  or deliberate caret does not acquire select-all. The delayed-reset Tab test
  now checks selection too. Removed StepperField's unused `focused` signal;
  focus loss still settles the field.
- The rig types a valid replacement, lets it preview, then cancels it. This
  has no idle timer or 220 ms deadline; pending-step cancellation remains in
  the controlled QML tests. Right probes whether the first page stop is reset
  or range, so a baseline-matching Icons group is supported. The reverse Tab
  count uses the host's canonical snapshot after the edits, since those edits
  can change reset availability. The old run's log now says which control
  each key actually reached.
- Six new cases cover pointer opens during wheel glide and selection across
  changed echoes. The four cases that should change failed before these nits
  were fixed; all six pass afterward, as do the keyboard-reveal checks. The
  full native suite reports 122 QML passes, all eight CTest suites pass, and
  Node tests and `scripts/stacks-run.sh --check` pass.
- Checkout Wayland rig `qml-keyboard-nits-reset`: the first stop is the
  enabled reset. Right on the range saves 59; typing 60 then Escape keeps
  59, and Up saves 60. The rest of the menu/picker/ring/scroll sequence passes
  and closing leaves no Settings process. The rebuilt release 99 passes
  `makepkg -f -c --nodeps` under `en_US.UTF-8` and `TZ=America/New_York`,
  including Rust/frontend/Node/native checks. Its six changed runtime QML
  files match the working tree and QML tests remain excluded.
- Installed-layout Wayland rig `qml-pkg99-keyboard-nits-baseline` starts
  with Icons matching baseline: the first stop is the range. Right saves 61,
  typing 62 then Escape keeps 61, and Up saves 62. Both rig variants record
  eleven states, pass the new assertions, and close without a Settings
  process remaining. Glide and changed-echo timing use the controlled
  offscreen regressions; the Wayland runs exercise native focus, keys, menus
  and the picker.

**Stage 5, step 1 — 2026-11-04 (package release 100): QML by default.**

- User decisions (2026-11-04): two steps. Release 100 makes the QML
  Settings the default and keeps WebKit as a fallback; release 101 deletes
  the WebKit Settings, the Svelte frontend and its toolchain. The parked
  WebKit Settings-opening work is deleted outright: the untracked
  `docs/settings-opening.md`, `src/settings_open.rs`, `src/surface_alpha.rs`,
  `frontend/src/lib/settings-opening{,.test}.js`, and the stash holding
  `src/settings_open_trace.rs`. The gitignored chat exports in `frontend/`
  move to `transcripts/` when `frontend/` goes.
- `settings_view::qml_requested` is true unless
  `SURFBOARD_SETTINGS_FRONTEND=webkit` (a pure `qml_for`, unit-tested);
  `=qml` and an empty value also mean QML. The Updates and Advanced
  frontend line follows it.
- Wayland rig `settings` step, checkout release build, both with nothing
  left after close:

  | | Settings processes | Open → mapped |
  |---|---|---|
  | `qml-s5-default` (no variable) | Quickshell on `settings/shell.qml` | 314 / 390 ms |
  | `qml-s5-webkit` (`=webkit`) | WebKit web and network processes | 149 / 178 ms |

  As stage 1 measured, WebKit maps sooner and fills in later; QML's first
  frame has the content. The rig's `SETTINGS_QML` now treats an unset
  variable as QML.
- Package release 100 (`makepkg -f -c --nodeps`, its Rust/frontend/Node and
  native checks pass). Installed-layout rig `qml-pkg100-default`, no
  variable set: `settings` opens Quickshell Settings (mapped 389 / 463 ms)
  with no WebKit process, and `settingskeys` passes its assertions (icon
  size 58 → 59 on the range, 59 after the cancelled typing, 60 after Up).
  Escape closes with nothing left. The Settings logs have only the portal
  app-id warning.
- Live, release 100 (user, 2026-11-04): installed and checked, everything
  as before.

**Stage 5, step 2 — 2026-11-04 (package release 101): WebKit and Svelte
deleted.**

- User decisions (2026-11-04):
  - The two assets the host builds from move to a root `assets/`
    (`app-icon.png`, the 1024 px master, and `stack-close.svg`).
    `dock_icons.rs`, `apps.rs`' dev-tree fallback and the PKGBUILD's hicolor
    icons read them there. The Settings copy of the app icon is 228 px, too
    small for the 512 px hicolor size.
  - The Updates "This build" line drops `frontend qml`, and `surfboard
    --build` drops `frontend=`. Copy Diagnostics never had the field.
  - `nodejs` becomes a `checkdepends`: `check()` still runs the node suites
    for the QML libraries. Bun was measured as the runner: it runs the same
    26 files unchanged (254 of 254 tests pass on either runner), in about
    0.55 s warm against node's 0.78 s, using about 150 MiB against 90–100.
    Node stays, since the files use `node:test`.
  - The old docs stay as history, with a note at the top
    (`settings-ui.md`, `settings-ui-redesign.md`,
    `high-refresh-rendering.md`).
  - The one-time `svelte-dock` → `surfboard` config folder move goes, along
    with `install-desktop.sh`'s removal of the old desktop file names: only
    the user ever ran the old name, and neither leftover exists.
- Deleted:
  - all of `frontend/` (48 tracked files after the two asset moves, plus
    the untracked `node_modules`, `dist` and dev-server log);
  - `src/settings_window.rs`, `src/webhost.rs` and `src/monitor_shim.rs`,
    with `-rdynamic` in `build.rs`;
  - the `webkit6` crate (`Cargo.lock` also loses `javascriptcore6` and
    `soup3`), and the `--settings-surface` branch;
  - `settings_view`'s WebKit spawn path, `qml_requested`/`qml_for` and its
    `qml` flag, so the catalog always goes out with its small icons;
  - the `settings_shape` and `wayland_mask` `#[path]` includes of the
    plate's files (the plate keeps them);
  - the window commands only the WebKit process acted on
    (`SettingsCommand::{Close, Minimize, Zoom, OverlayState}`); the QML
    window closes and minimizes itself and asks for zoom with
    `{"zoom": true}`;
  - `webkitgtk-6.0`, `bun` and `nodejs` from the PKGBUILD's dependencies,
    and its frontend build, test and install.
- The four gitignored chat exports moved to `transcripts/`. Dock-era
  WebKit comments in `main.rs`, `apps.rs`, `settings_zoom.rs` and
  `menu/main.cpp` are reworded. `src/wl.rs`'s anchor height now names its
  real partner, the literal 256 in `shell.qml`'s `publish()` minimize
  rects (it named `App.svelte`).
- `scripts/release-check.sh` called `scripts/stacks-run.sh` directly, but
  that script is tracked without the exec bit, so the gate stopped there. It
  now runs it through `bash`.
- Checks:
  - `cargo build --release`: no warnings;
  - `cargo test --release`: 203, 9, 10, 70 and 5 tests pass;
  - `ctest` (`TZ=America/New_York`, `C.UTF-8` and `en_US.UTF-8`): 8 of 8,
    with the Settings suite's 122 checks;
  - `node --test`: 254 tests pass;
  - `stacks-run.sh --check` and `release-check.sh` pass.
- Package release 101 (`makepkg -f -c --nodeps`, with no bun on PATH):

  | | Release 100 | Release 101 |
  |---|---|---|
  | Package | 11,462,936 B | 6,917,246 B |
  | Installed | 33 MiB | 17 MiB |
  | `/usr/bin/surfboard` | 24.2 MB | 8.9 MB |
  | `ldd` lines | 159 | 114 |

  The package lost exactly `/usr/share/surfboard/frontend/` (six files).
  Its binary has no `--settings-surface` string, `ldd` finds no WebKit,
  JavaScriptCore or soup, and the hicolor icons are byte-identical to 100's.
- Memory, Wayland rig `settings` step, the two extracted packages
  alternated (the step now records the host's WebKit, JavaScriptCore and
  soup mappings). Release 100's host maps `libwebkitgtk-6.0`,
  `libjavascriptcoregtk-6.0` and `libsoup-3.0` at startup without using
  them; release 101 maps none:

  | Host PSS (MiB) | before | open-1 | closed-1 (10 s) | open → mapped (ms) |
  |---|---|---|---|---|
  | `qml-ab101-100-1` | 83.3 | 93.2 | 74.8 | 341 / 340 |
  | `qml-ab101-101-1` | 65.7 | 76.7 | 57.8 | 340 / 379 |
  | `qml-ab101-100-2` | 83.9 | 96.0 | 76.5 | 339 / 415 |
  | `qml-ab101-101-2` | 65.1 | 77.0 | 58.0 | 394 / 364 |

  The host is about 18 MiB smaller at every point; open timing is
  unchanged.
- Rig, no variable set:
  - `qml-r101-checkout2` (checkout release build) and `qml-pkg101-a` (the
    package) run `settings` and `settingskeys`. Both leave nothing after
    close, and the icon size goes 58 → 59 on the range, stays 59 after the
    cancelled typing, and reaches 60 on Up.
  - `qml-pkg101-pages` (the package) runs `settingspages`, `settingsfiles`
    and `settingsstage4` to the end. The Updates page reads "release ·
    built 4 Nov, 03:31".
  - The Settings logs have only the portal app-id and theme warnings.
- Live, release 101 (user, 2026-11-04): checked, everything as before,
  with one exception. The first two host starts after the install (the
  install's restart and one by hand) began hidden behind a window. On
  every reveal the plate came up without icons: the QML dock's startup
  sequence never ran (no `startup` frame line, and the stacks helper never
  warmed). The host's six-second settle fallback reveals the plate anyway.
  The next two starts were normal. No log has an error. Until then, every
  live start since 1 November that began hidden had run the sequence,
  including restart spam under `stress -c 16`. A rig step,
  `hostcoldhidden` (whole-host restarts behind a maximized window, with
  the edge reached 0–5 s after the spawn), passed 14 of 14 on package 101.
  The fix goes in release 102.

**Release 102 — 2026-11-04: a watchdog for the startup reveal.**

- User decision (2026-11-04): the root cause of the stall above is not
  confirmed, so release 102 adds a watchdog and gate logging rather than a
  guess. Reading `Startup.qml` gives one way the stall could become
  permanent: a lost chain leaves `pending` set, and every later
  `scheduleReveal` returns early. But each step of the chain either times
  out or runs again on the next reveal, so a chain can only be lost by an
  exception (for example, one queued frame callback throwing drops the
  rest of that frame), and that would have been logged.
- `lib/startup-gate.mjs` (node-tested): `watchdogEligible` is true when the
  dock is on screen at rest, with tiles and a settled row, and the startup
  reveal has neither begun nor finished. One exception: a plate that has
  been shown but has not yet mapped under the window is a legitimate wait,
  with its own two-second fallback. `gateLine` formats the gate's state.
- `Startup.qml`:
  - a one-second watchdog runs the reveal itself if that state lasts: it
    shows the plate, waits for the window to map above it, then calls
    `begin`. On the normal path the reveal begins a few frames after the
    state starts, or during the slide-in, so the state never lasts.
  - When the watchdog fires it always logs one warning,
    `[startup] watchdog: ...`, with the whole gate: last step, `pending`,
    decode state, layout and plate signals, stacking, hidden/sliding and
    queued frame callbacks.
  - Under `SURFBOARD_REVEAL_DEBUG=1`, every gate step logs a `[startup]`
    line.
  - Test scaffold `SURFBOARD_STARTUP_STALL=1`: the first reveal scheduled
    loses its chain with `pending` left set.
- Wayland rig:
  - The first version also required the window to be mapped above the
    plate (`stacked`). The package run `qml-pkg102-edge0` (pointer already
    on the edge at spawn, stall injected) showed that was wrong: the stall
    hit before the reveal had shown the plate, so neither the plate nor the
    window ever mapped, and the watchdog waited forever. Stacking is now
    awaited only once the plate is shown, and the rescue shows the plate
    itself.
  - Checkout, with the stall injected: `qml-r102-stall2`, six host
    restarts, the edge reached after the tiles, at the spawn, or 0.5 or 2 s
    after it. Each logged one watchdog warning and one `begin`; the dance
    started 1.34–1.43 s after the slide was scheduled, and the shots show
    the icons up.
  - Checkout, normal path: `qml-r102-normal2` runs `startup`, `restart`,
    `dodge`, `bouncehide`, `coldhidden`, `hoststart` and four
    `hostcoldhidden` cycles. Every dock start that lived to its reveal took
    the normal gate path to `begin`, with no watchdog line and no QML
    errors.
  - Package release 102 (all `makepkg` checks pass; 259 Node tests), four
    `hostcoldhidden` cycles each way: `qml-pkg102b-stall` rescued 4 of 4
    through the watchdog, and `qml-pkg102b-normal` revealed 4 of 4 with no
    watchdog line.
- Live, release 102 (user, 2026-11-04): installed and checked, all as
  expected, no stall.

**Startup watchdog review fixes — 2026-11-04 (package release 103):**

- Only an active, bounded stacking wait suspends the watchdog. Hidden warm-up
  shows the plate without creating that wait, so a lost visible-state
  evaluation can now recover even while the stacking acknowledgement is
  absent. The wait has a two-second deadline. Completion or cancellation
  stops that timer and releases its callback. Stacking
  completes on the host's `iconsStackedChanged` signal, without polling.
- A hide cancels an unstarted attempt immediately and clears `pending` and
  its stacking wait. Normal and rescue paths carry attempt tokens. Callbacks
  queued before the hide check their token and do nothing if their attempt
  was cancelled or replaced. The next visible cycle can start normally.
  Gate logs include `attempt` and `stackWaiting`.
- The original review's offscreen reproductions all pass. A dedicated
  `dockstartup` native suite runs the production `Startup.qml` with real
  timers, controlled host events and frame ticks. Nine cases (11 reported
  passes) cover the lost visible evaluation with and without stacking, a hide
  during normal/rescue waits with acknowledgement/timeout, the next visible
  cycle, hide/show before the old deadline, stale frames, and preserving an
  active wait's deadline. Hide/show before the old deadline is a lifecycle
  guard that also passes on release 102; it is not regression proof. Node
  tests cover the updated eligibility rule. The wait's replacement behavior
  is documented at `whenStacked()` for future callers.
- All nine native suites, Node tests and `scripts/stacks-run.sh --check`
  pass. The release 103 package passes `makepkg -f -c --nodeps` under
  `en_US.UTF-8` and `TZ=America/New_York`, including Rust/Node/native checks.
  Its startup files match the working tree, its runtime resolves to packaged
  paths, and both dock and Settings test fixtures stay excluded.
- Normal Wayland rig `qml-r103-normal` runs startup, surface restart,
  cold-hidden and two whole-host hidden starts (edge at spawn and after
  warm-up). Each hidden start reports one reveal start/completion. Five
  surface instances reached `begin`, with no watchdog warnings or QML
  errors.
- Installed-layout rig `qml-pkg103-stall`, with the lost-chain injection:
  both hidden host starts recover, with the pointer at the edge from spawn
  or arriving after hidden warm-up. Each logs one watchdog warning and one
  `begin`, and reports one startup/reveal completion. The captured dock has
  its icons up and the logs have no QML errors. The specific missed-evaluation
  and hide-during-wait races use controlled timing in the native regressions;
  the original live stall's root cause remains unconfirmed.
- Follow-up nits are folded into this release: stacking completion is
  signal-driven, wait replacement is documented, and the hide/show lifecycle
  guard was verified against release 102 as well. During final validation the
  system Qt changed from 6.11.1 to 6.12.0, requiring a native rebuild. Five
  existing preset checks depended on JSON property order; they now compare
  message contents structurally, preserving the same assertions on either Qt.
- The rebuilt Qt 6.12 package passes all checks, including 122 Settings and
  11 startup passes. Final installed-layout runs `qml-pkg103-nits-normal2`
  and `qml-pkg103-nits-stall2` each complete two hidden starts (edge at spawn
  and after warm-up). Every cycle has one startup/reveal completion; the
  normal cycles have no watchdog warning and the injected stalls each have
  one. No QML errors are logged. The updated system also produces GTK helper
  protocol/portal errors, and the plate is absent in the normal screenshot;
  these runs establish startup recovery, not renewed rendering parity after
  the system upgrade. The earlier Qt 6.11 runs above remain the visual evidence.

**Not covered yet:**

- the tooltip and menu colours are measured over the sidebar and content
  backgrounds, not derived;
- under valgrind (offscreen, software) Quickshell crashed once in
  `QQuickItem::geometryChange` during completion; eight native loads did not
  reproduce it;
- the startup stall's root cause: if it happens again, the watchdog's
  warning in the dock's Quickshell log names the step where the gate
  stopped.

## Memory follow-up — 2026-11-05 (releases 108–110)

The port's last item: the host diet and folding the dock into the stacks
process. Measured in the headless rig (`~/dev/surfboard-grid-rig/iconglass`,
steps `stackmem`, `RIG_HEAPSCAN`, `RIG_PRELOAD`, `RIG_PINS_KEEP`, `RIG_BASELINE`),
PSS:

| | before | after |
| --- | --- | --- |
| host (`surfboard`) | 64–69 MiB | 39 MiB |
| stacks helper, idle | 75 MiB | 71–75 MiB |
| stacks helper, after a stack has been open | 223–255 MiB, for good | 71 MiB, 10 s after it closes |
| dock surface (`surfboard-dock`) | 156–190 MiB | unchanged |
| an empty Quickshell with one panel | 85 MiB | — |

**The merge was dropped (user, 2026-11-05).** It would have saved only the
idle helper's 75 MiB. A helper that has shown a Grid or Fan keeps about
150 MiB more after it closes (scene graph, driver and decode state; a
periodic `malloc_trim` released none of it), and in one process that would
stay in the always-on dock, which cannot be restarted invisibly. A stack
crash would also have taken the dock down.

**Instead the helper is recycled** (`src/stacks.rs`, `schedule_recycle`): ten
seconds after a stack closes, if it has not been reopened, the dock retires
the helper that showed it and starts a fresh, prewarmed one. Opens stay
instant. A reopen within those ten seconds reuses the warm helper. The old
helper still finishes drags, file jobs and a clipboard it owns. Its late
`notify` and `launched` messages are now reported from any helper
generation, where they used to be dropped once a helper was replaced. In the rig:
232 → 71 MiB after closing, the reopened stack works, and closes again to
71 MiB.

**A recycled helper is warmed for the Grid (release 109, user request).**
A fresh helper's first opening was slower than a warm reopen. Profiled
(`openprof`, 4 fresh and 24 warm openings per case, the dock's scale), the
Grid of 50 drew its first frame at 122 ms against 110 ms warm, but its
previews finished at 292 ms against 96 ms: the fresh helper built every
delegate (42 ms against 1 ms) and decoded every preview again. The Fan
drew at 90 ms against 55 ms. The dock now remembers its last opening and
sends the fresh helper that opening as `{"op":"warm"}`, without a token and
with the full style. The helper adopts the folder exactly as an opening
does (`adopt()` in `stacks/ui/shell.qml`, shared by both) and runs its
selection without mapping the window, so no graphics context is created
and nothing is reported. Its warm Grid keeps rows, delegates and decoded
previews for the opening that follows. Warmed, that first Grid opening
drew at 100 ms with every preview ready at 30 ms, as warm as a reopen. It
costs the fresh helper about 60 MiB (71 → 133–137 MiB PSS for Downloads,
117–121 for a smaller folder; a used helper was 188–232). Only a Grid is
warmed: the Fan rebuilds its rows at every opening, and warming gained it
5 ms for the same memory. Hosted test
`test_warm_prepares_silently_and_the_next_opening_shows`.

**The host no longer holds icons as base64.** It held 18.7 MiB of
`data:image/…;base64` text (47 strings, measured by scanning its heap), much
of it your 1024 px pin icons. The resolver now hands each theme or path icon
over as its file's `file://` URL, checked but not read (`src/apps.rs`). The
dock masters, the Settings catalog and the edit dialog (given a plain path)
read the file when they render it, keyed by path, size and modification
time. A pin icon file deleted from disk keeps its last master for the
session, as the cached base64 did. Pasted `data:` overrides are unchanged. The dock's icons are
pixel-identical in the rig (at most 1 level). With the base64 gone,
`malloc_trim` frees nothing more on the host (39 against 41 MiB), so there
is no trim call.

**Process names.** The Quickshells ran as `quickshell` in process monitors.
They now start through `$XDG_RUNTIME_DIR/surfboard/exec/<binary hash>/<name>`
symlinks with argv[0] set (`stack_runtime::quickshell_command`):
`surfboard-dock`, `surfboard-stacks`, `surfboard-settings` (the kernel's
process name keeps the first 15 characters, as with the other helpers).
`/proc/<pid>/exe` still resolves to Quickshell, so KWin's class for layer
surfaces, the `quickshell@dock` blur key, Wayland grants and Quickshell's
crash handler are unchanged. `BlurShape` now reads its class from
`/proc/self/exe`, because Qt's `applicationFilePath()` follows the symlink
name (CTest `blurshape-renamed`). Settings' app id
`surfboard-settings-surface` gets an identity-only
`surfboard-settings-surface.desktop` ("Surfboard Settings"), so the global
menu names it.

**Quickshell's allocator (release 110).** The dock surface sat about
95 MiB above an empty Quickshell, whatever the number of tiles (6 pins
166 MiB, 23 pins 156 MiB). heaptrack (rig, `RIG_HEAPTRACK_WAIT=1`, the dock
under a `SURFBOARD_QUICKSHELL` wrapper) put its peak malloc heap at only
35.7 MiB. Quickshell links jemalloc 5.4, whose own `operator new` heaptrack
does not see, and glibc's `malloc_trim` never touched these processes. By
default jemalloc keeps 4 arenas per CPU (80 on this machine), and purges an
idle arena's freed pages only when that arena allocates again: about 40
retained blocks of 4–32 MiB. The host now starts every Quickshell with
`MALLOC_CONF=background_thread:true,narenas:2,dirty_decay_ms:1000,muzzy_decay_ms:1000`
(`stack_runtime::MALLOC_CONF`). A `MALLOC_CONF` of the user's own wins, and
the native module drops ours once jemalloc has read it, so files and apps
opened from a stack never inherit it (`stacks/native/processenv.cpp`, CTests
`processenv-*`). The drop runs when the native library loads. The QML plugin
always needs that library, but a test that calls nothing in it loses it
under makepkg's `-Wl,--as-needed`, so the test takes the drop function's
address (the first 110 package build failed there). Rig, PSS:

| | jemalloc defaults | tuned |
| --- | --- | --- |
| dock surface | 183–184 MiB | 89–91 MiB |
| stacks helper, idle | 77 MiB | 50 MiB |
| stacks helper, Grid open | 256–267 MiB | 139–155 MiB |
| stacks helper, recycled and warmed | 126–127 MiB | 82–83 MiB |
| Settings, open | 196–208 MiB | 119–120 MiB |
| the dock's whole process tree | 558 MiB at the start of this follow-up | 289 MiB |

Arena count did most of it (4 arenas alone: dock 104–109 MiB), the 1 s
decay a little (decay alone: 147–149 MiB), and the background thread the
rest (without it 102–107 MiB). One or two arenas measured within 2 MiB of
each other; two keep the main and render threads apart. Frame timing over
nine hover sweeps was unchanged (p50 16.66 ms both, p95 17.40 against
17.47 ms, late frames 2.1 % against 2.0 %, all rig stalls). So was stack
opening (warmed Grid 100 → 91.5 ms, warm Grid 121.5 → 118.5 ms, Fan within
1 ms). The rig runs at 60 Hz: 120 Hz is checked live.

## Startup rescue — 2026-11-08 (package release 125)

**The stall again.** After installing release 124, three host starts in a
row (the install's restart at 02:58:59, one by hand at 02:59:08, the
reinstall's at 02:59:18) stalled as after 101: the dock was hidden behind a
window and its icon window mapped, yet on reveal the plate came up without
icons. The stacks helper never started (it waits for `startup.done`), and
no log said anything. The dock was byte-identical to release 123's, which
had started normally. Every stall so far followed an install, and the
installs' pacman hooks ran in the same second (systemd's user manager
re-exec, `gtk-update-icon-cache`, `update-desktop-database`). A restart
afterwards with `SURFBOARD_REVEAL_DEBUG=1`, still hidden, ran the gate
normally: `evaluate:hidden`, then on reveal `schedule`, `begin`, 24 icons.

**Not reproduced.** The rig ran 36 hidden cold starts (`hostcoldhidden`)
without a stall: the user's live config (`RIG_LIVE_CONFIG=1`, a read-only
copy), no gap between the old host's exit and the new spawn
(`RIG_HCH_GAP=0`, as `systemctl restart`), the edge reached after the
tiles, at the spawn, or 0.5 or 1.5 s after it, and the QML disk cache off.

**What the stall's state says.** The watchdog never fired, so one of its
conditions was stuck itself (the dock believing it was hidden or still
sliding, or its row never settling). The host, meanwhile, has three silent
failure-only fallbacks that raise or settle without the dock: it forces the
plate's reveal when the dock does not answer `revealready` within 1.5 s; it
finishes a reveal whose slide stream went quiet (deadline: the slide plus
250 ms); and it treats the startup as settled after 6 s without
`startupdone`. Any of them shows a plate with no icons and leaves no trace.

**User decision (2026-11-08): diagnostics and a rescue, in one release.**
The install is the reproduction and the user installs every release, so
the next install exercises both:

- Host (`src/main.rs`), always on, one line each, only on those paths:
  `[vis] warning: the dock did not answer reveal N within 1.5 s ...`,
  `[vis] warning: the dock's reveal N went quiet (...) ...` and
  `[vis] warning: no startupdone from the dock within 6 s ...`. The first
  two also ask the dock for a rescue (`startupRescue`, with
  `reveal-forced` or `reveal-quiet`). The hide deadline stays silent: it
  fires on every normal hidden cold start, before the dock is up.
- Dock (`Startup.qml`, `Visibility.qml`):
  - `hostRescue(reason)`: the host raised the plate without this surface.
    The row lands on screen (`Visibility.landShown`; a slide still running
    after a forced start is left to land, a quiet one is cut), and if the
    startup reveal has not run, it runs (`forceRescue`, the watchdog's
    rescue without its conditions). A healthy dock does nothing.
  - A stuck check behind the watchdog (`lib/startup-gate.mjs`
    `stuckEligible`, `STUCK_MS` 3 s): on screen with tiles, the startup
    reveal neither begun nor finished, and no gate step for 3 s (every
    `trace`, the rescue and a stacking wait count as progress). It lands
    the row and runs the reveal whatever else the gate waits for: a slide
    that never got its frames, a row that never settled.
  - Every rescue (watchdog, stuck, host) sends `startuprescued` with its
    reason and the gate as it stood. The host logs
    `[startup] warning: the dock's icons were stuck (...) and were rescued;
    <gate>` and posts one notification per host start ("The Dock recovered
    from a stall", kept in the history; `notify::background_error`).

**Checks.** `cargo test` (the bridge parses `startuprescued`); Node 275
(`stuckEligible`: it covers each state the watchdog skips, never a hidden
or revealing dock); the `dockstartup` suite with five new cases (a stuck
slide rescued by the stuck check; gate progress deferring it; the host's
rescue of a row left hidden; a healthy dock ignoring it; a forced slide
left running). The first version of the stuck check fired during the
watchdog rescue's own two-second stacking wait and restarted it
(`test_missedVisibleEvaluation`, "no stacking wait"): the rescue and the
wait now count as progress.

Rig, headless KWin, live config:

- `stall-fp1`: eight hidden cold starts and the run's visible start, no
  warning and no rescue anywhere.
- `stall-scaffold1` (`SURFBOARD_STARTUP_STALL=1`): the watchdog rescues
  both starts; the host logs one warning each with the gate
  (`step=schedule:stall-test ... pending=true`).
- `stall-slide2` against `stall-slide-old` (`SURFBOARD_SLIDE_STALL_MS=1500`:
  the dock blocks for 1.5 s as its slide starts): the host forces the
  plate, finishes the quiet slide and asks for rescues, each logged;
  2.5 s after the edge both builds still show a bare plate, 3 s later both
  show every icon. The scaffold delays, it does not strand, so it exercises
  the failure paths but is not the live stall.

**Still open:** the root cause. With the release installed, the next stall
names its path in the journal (`journalctl --user -u surfboard`) even
without `SURFBOARD_REVEAL_DEBUG`, and it should heal itself with one toast.
Release 125 installed (2026-11-08): no stall that time.

**When it stalls again** (toast "The Dock recovered from a stall", or a
plate without icons):

1. `journalctl --user -u surfboard --since -15min | grep -E 'warning|rescued'`.
   The host's `[vis] warning` lines say which fallback raised the plate;
   the `[startup] warning: ... were rescued (<reason>); <gate>` line gives
   the reason and the gate as it stood:
   - `reveal-forced`: the dock never answered `revealready`: its two-frame
     prepare got no frames, or the host's `setVisibilityState` arrived
     before the dock was `ready` (calls before `ready` are dropped,
     `dock_qml.rs`).
   - `reveal-quiet`: the dock's slide stream stopped mid-reveal: its frames
     stopped.
   - `stuck`: the gate made no progress for 3 s on screen; the gate line's
     `slideReady`, `ready`, `sliding`, `stackWaiting` and `step` say where.
   - `watchdog`: a chain was lost with everything else in place.
   - `no startupdone ... within 6 s` alone: the hidden warm-up's
     `startupdone` (sent one frame after `evaluate:hidden`) never went out,
     so the dock got no frame while hidden.
2. With `SURFBOARD_REVEAL_DEBUG=1` in the user manager's environment
   (`systemctl --user set-environment SURFBOARD_REVEAL_DEBUG=1`, then a
   restart), the dock's log (`/run/user/1000/quickshell/by-pid/<pid of
   surfboard-dock>/log.log`) has every `[startup]` gate step and `[slide]`
   line, and the host's journal its `[vis]` debug lines.
3. If the plate shows without icons and there is no toast: the host
   believes the reveal went normally and the dock is stuck where neither
   check looks (a hidden `visibility.hidden` with no host fallback). The
   window list (a read-only KWin script printing `workspace.stackingOrder`,
   as `drive.py`'s `stacking_order`) shows whether the icon window is
   mapped and where the plate rests. A dock that ran fine before and an
   output that went away (a VT switch, a monitor) is "Output loss" below.
4. Rig: `iconglass/drive.py` step `hostcoldhidden` with `RIG_LIVE_CONFIG=1`,
   `RIG_HCH_GAP`, `RIG_HCH_EARLY`, `RIG_HCH_LATE`; scaffolds
   `SURFBOARD_STARTUP_STALL=1` and `SURFBOARD_SLIDE_STALL_MS`.

## Settings scrolls as the Grid — 2026-11-08 (package releases 127–129)

The section column moved from its WebKit-parity wheel lerp to the Grid's
scrolling (`MomentumFlickable`, native module): accelerated touchpad tracking
drawn between the events' times, momentum, eased 72 px notches, rubber bands
at both ends, keys gliding on the wheel's spring. Log, measurements and
limits in [stacks-grid-revamp.md](stacks-grid-revamp.md) ("Touchpad
scrolling after macOS, and Settings scrolls as the Grid").

## Settings maximized chrome and close edges — 2026-11-09 (package release 130)

**Square when maximized.** Round-Corners excludes every `surfboard*` class,
so Settings draws its own chrome and kept it when KWin maximized it.
`SettingsWindow.squared` (Quickshell's `maximized || fullscreen`, KWin's
xdg state however it was set) now takes the radius to 0. That covers the
shell fill, the sidebar and pane corners, and the input mask (a full rect;
its corner ellipses are empty). It also hides the double outline and turns
off `WindowFrame`'s resize edges. The zoom (vertical maximize) and quick
tiles stay rounded (user, 2026-11-09). Better Blur's radius override
already squares itself for `MaximizedState::Complete` and fullscreen; no
fork change. The zoom script now restores a fully maximized window on both
axes. Before, it toggled only the vertical axis and left Settings full width
at its old height.

Rig (`iconglass/drive.py` step `settingsmax`, runs `settingsmax-1`/`-2`):
KWin's own slots (maximize, vertical maximize, quick tile left, fullscreen)
and the green light. Corner crops show square fill with blur into the
corners for maximize (`maximizeMode` 3) and fullscreen. They show the
rounded double outline for normal, vertical (1) and left tile. The green
light on a maximized window restores 898×988 (mode 0), and a second press
zooms (mode 1). Live check still open: Meta+PgUp, Alt+F3 and a drag to the
top edge on the real desktop, with the real dock's strut.

**Close edges were KWin's repaint rect.** In the user's recording
(2026-11-08 23-45-53, 120 fps), the 6–7 device px at the window's left and
right edges stayed pixel-identical for the whole 125 ms close, while the top
rows repainted. Per-frame change extents stop at those columns. The cause is
KWin 6.8.2 `AnimationEffect::updateLayerRepaints()` (the same code in
6.3.0). For a Scale animation it multiplies the repaint rect's width by
`max(from, to)`. For a scalar (one-dimensional) scale with no anchor it
leaves the height alone, while `paintWindow` scales both axes. kinetic_scale
closes from 0.99, so each frame repaints a rect 0.99 × as wide. The 0.5 % per
side the full-size window drew last is never damaged again until the deleted
window goes: 0.005 × 904 × 1.5 = 6.8 device px. Decorated windows hide it in
their shadow margin; Settings has no margin and an outline at its edge. That
it happens "sometimes" is unverified: likely when nothing else (the window
underneath, the dock) damages that area during the close.

Fix (user's choice), outside this repo: `kinetic_scale`'s `slotWindowClosed`
(`~/.local/share/kwin/effects/kinetic_scale/contents/code/main.js`, backup
`main.js.bak-surfboard-close-repaint`) repaints the window's expanded
geometry once after `animate()`. It calls
`effects.addRepaint(x, y, w, h)`; `EffectWindow.addRepaintFull()` is not
scriptable. The look is unchanged (0.99 → 0.925) and every window that
closes through it is fixed. A rig probe (`settingsmax-3`) showed the call
running for Settings and the fixture windows without errors. Rig screenshots
cannot show the bug: KWin 6.8 ScreenShot2 renders a fresh scene with full
damage. Only a recording of the real output shows it. Upstream bug worth
filing: the scale-down repaint rect should never be smaller than the area
the window last painted.

## Output loss — 2026-11-13 (package release 136)

**The stall.** Release 133, the dock up since Nov 10. At 15:31 the screen
locked, three wrong passwords locked the account (pam_faillock), and the
user switched to tty3 three times (15:33:16, 15:33:54, 15:34:12). Every VT
switch removes all outputs: each Qt client logged `There are no outputs -
creating placeholder screen`, and KWin closed and destroyed every layer
surface (its lock-screen trace listed the plate, the tooltip, the host's
edge strip and the dock's `quickshell` window). After the unlock the plate
stood revealed and zoomed, the tooltip up, and no icons: a KWin window list
had no window of the dock's process at all. Hover stayed on Visual Studio
Code. Not a startup stall (no rescue applies: the startup was long done).

**Why.**

- Quickshell answers a layer surface's `closed` by closing the QWindow (as
  for Alt+F4 on a stack), and the icon window's only map trigger was
  `visible: dock.iconsStacked`, still true: nothing showed it again.
- gtk-layer-shell (1.3) maps its windows again by itself on any change to
  the output list, even when the output removed is another one: an unmap,
  then a map with a new GdkSurface. The plate maps last, so KWin stacks it
  above the icons (same Top layer, map order: ZPR-25), and its mask (input
  region and effect objects) stayed with the old GdkSurface.
- The host's plate handshake was one-shot (`PLATE_MAPPED` once).
- Hover: after the unlock the host's edge strip seeded the pointer
  (`seedPointer`) and the row zoomed. The leave comes from the icon
  window's `HoverHandler`, which no longer existed.

**Rig.** `iconglass/drive.py` step `outputloss`, with
`RIG_KWIN_ARGS="--output-count 2"`: KWin refuses to disable its last output
("Disabling all outputs through configuration changes is not allowed"), so
one of two goes away. Three cycles (`RIG_OL_CYCLES`) of disable, wait
(`RIG_OL_GONE`, 3 s), enable; then reveal, hover a tile, leave. Options:
`RIG_OL_HIDDEN=1` hides the dock behind a maximized window first (the live
state), `RIG_OL_OUTPUT` picks the output (default: the dock's),
`RIG_OL_HOVER=1` holds the pointer on a tile as the output goes. On release
133 (`RIG_DOCK=/usr/bin/surfboard`):

- The dock's output (`ol-pkg133-own`): the icon window never came back.
  The plate, tooltip and strip did, on the remaining output.
- The other output (`ol-pkg133-two`): the icon window survived under the
  re-mapped plate (icons behind the plate), and the row stayed zoomed after
  the pointer left.

**Fix.**

- Plate (`surfboard-plate.rs`): every map after the first is announced as
  the first is (`PLATE_MAPPED` once the new surface has painted), every
  unmap as `PLATE_UNMAPPED`, one stderr line each. The mask is built again
  on the new surface.
- Host (`src/icon_stacking.rs`, unit-tested): the first map sends
  `setIconsStacked` as before, every later one `restackIcons`. The dock's
  `surfacelost` logs a warning, retracts the host's pointer state
  (`icon_surface_lost`: a leave, then the hide policy) and waits for the
  plate's next map. With the plate up (its unmap may still be in its pipe)
  it restacks after 0.5 s, doubling to 8 s while losses repeat before the
  plate maps again.
- Dock (`IconRestack.qml`; `tst_IconRestack.qml` in the `dockstartup`
  suite): a window hidden behind the shell's back reports `surfacelost`
  once and drops its hover; `restackIcons` passes the window's `visible`
  binding through false for one turn, so Quickshell makes a new surface,
  above the plate.
- Tooltip (`surfboard-tooltip.rs`, user decision the same day): it is
  re-mapped as the plate is, on a new GdkSurface. Its empty input region was
  set once on the first surface and its alpha object is dropped on
  unrealize, so after any re-map it lost its fade (immediate show and hide),
  its blur region stopped following the bubble, and a shown tooltip took
  clicks. On every later realize it now clears the input region again and
  builds the alpha object at the fade's current opacity, with the bubble's
  mask; an unfinished fade is armed again (a tick from before the unrealize
  may not survive it). One stderr line each.

**Checks.** `cargo test` (`icon_stacking`, the bridge's `surfacelost`), Node
285, `stacks-run.sh --check`, ctest 13/13 (six new `dockstartup` cases). Rig
on the new build:

- `ol-fix1-own`: one `surfacelost`; after every cycle the icons are back
  above the plate (six restacks: gtk-layer-shell re-maps on the removal and
  again on the return); hover zooms with its tooltip, and the row rests
  after the pointer leaves.
- `ol-fix1-other`: six restacks, the icons above the plate; leaving hides
  the dodged dock again.
- `ol-fix1-hover`: one loss with the pointer on a tile, released on the next
  motion. A dock carried under a still pointer (the other output shifting to
  the origin) keeps its zoom until the pointer moves: KWin sends no crossing
  without motion.
- `ol-fix1-regress` (rest, dodge, coldhidden, restart, four hidden cold
  starts): no restack, no warning, the startup stacking unchanged.
- Tooltip (`RIG_OL_FADE=1` times the tooltip's park after the pointer
  leaves, from KWin's geometry changes): 222 ms with no output change
  (`ol-fade-base2`), 262 ms after three cycles (`ol-fade-fix2`), so the
  fade runs; each re-map logs `alpha true` (`ol-fix2-own`: six). On release
  133 (`ol-fade-pkg133`) the tooltip never parked: the stuck zoom above held
  it up. `ol-fix2-sweep`: a hover sweep after three cycles runs clean.

**Live: user-verified 2026-11-13 (release 136), "works flawlessly."** VT
switches with the dock revealed and hidden. The journal shows each switch's
two phases. Going to the console the icon window is lost, but
gtk-layer-shell keeps the plate mapped while the outputs are gone, so the
host restacks after its wait (0.5 s, 1 s for a second loss) onto no real
output. Coming back the plate unmaps and re-maps (`same GdkSurface: false`),
KWin takes that interim window again (a second `lost`), and the restack after
the plate's map puts the icons on top. The interim map is wasted but harmless
and bounded by the backoff. A tooltip shown during a re-map comes back at
`opacity 1.00`.

**Not covered.** With several monitors, which output the dock comes back on
stays the compositor's choice (open: output pinning).

**When it happens again:** `journalctl --user -u surfboard | grep -E
'\[plate\]|\[dock\]|\[tooltip\]'` has each plate unmap and re-map, `the
icons map again above the plate` for each restack, `warning: the icon window
lost its surface` for each loss and `surface made anew` for each tooltip
re-map; the dock's log has the `[surface]` lines.

## Row changes while zoomed, and the auto-fit ease — 2026-11-25

The user found a tile entering or leaving while the dock is zoomed
stuttery and janky (the dock's growing or shrinking, the other icons
sliding), and the same with auto-fit's size changes.

**Measured** with a per-frame recorder (rig step `zoomenter`, below): each
rendered frame's tile centres and sizes and the plate width sent, as the
Loose app's tile enters and leaves, at rest and zoomed with the pointer near
the row's right end, by default and with auto-fit (`icon_size` 96).

- At rest the row slide moves the kept tiles 10.0, 8.3, 5.4, 3.8 … px a frame.
- Zoomed, the kept tiles near the pointer jumped 38 px in the first frame,
  the entering tile showed one frame unmagnified and then jumped 55 px, and
  the plate stepped 76 px in one frame while the icons slid. With auto-fit,
  57 px in a frame and a plate pulse (+60, −19, −13, −9).
- Auto-fit at rest wobbled: the first tile moved −2.0, −0.7, +0.5, −0.6,
  −1.1, +0.1, −1.3 … px a frame through the ease.

**Causes.**
- The zoom read the row at its new rest place at once, while the tiles are
  drawn there only once the row slide (`rowShift`) and the slot flips have
  run, so the zoom under the pointer jumped to the row's new place.
- The per-tile shape smoothing was an array by slot, reset whenever the
  count changed: every tile's shape snapped to its target, the newcomer's
  from nothing to full.
- Tiles read their pose by slot, so between a tile entering and the next
  zoom frame the slots had moved but the pose had not (the stale frame).
- Zoomed, the frame loop streams the plate as-is (`snap`), so a new slot's
  width reached the plate in one frame; at rest the plate eases a step.
- A row change woke a parked zoom loop with the capped 64 ms gap since the
  last move, taking a new tile two thirds of the way in one frame.
- Through an auto-fit ease, `rowCx` was rounded to whole px and each tile's
  rest box snapped to the device grid every frame.

**Fix.**
- `lib/zoom-row.mjs` (tested in `stacks/dock-zoom-row.test.mjs`): the
  magnified row's layout (`magnifiedRow`), the shape smoothing by tile key
  (`smoothShapes`: a new tile grows in from 0, the others carry on) and the
  place of a tile with no pose yet (`entryShift`, where the next frame's
  layout puts a scale-1 tile beside its neighbour). A scale-1 tile entering
  or leaving leaves the others' shifts as they were (tested).
- `Magnifier.qml`: the envelope reads each tile where it is drawn (rest
  centre + `rowShift` + its flip, `dock.tileFlips()`); a leaving tile's shape
  goes to 0, so its slot takes no magnified width with it; poses by tile key
  (`zoomOf`, `shiftOf`); the plate goes out as the envelope less the slide
  on either side (`plateEnvelope − 2·rowShift`) and the input region covers
  the row wherever it is drawn; a wake from a row change (`schedule(true)`)
  takes one frame's step.
- `shell.qml`: through an auto-fit ease `rowCx` is unrounded and the tiles
  skip the device snap (both return when it ends).

**Measured after** (`zoomenter-4`, `zoomenter-fit3`): zoomed, the kept tiles
move 10.6, 10.8, 10.2, 7.5, 5.7, 4.1 … px a frame (the rest slide's first
frame is 10.0), the entering tile grows 1.01, 1.06, 1.15, 1.21 … to its
1.46, and the plate eases +21, +18, +13, +9, +6 …; zoomed auto-fit's first
frame (22.9 px) equals the rest's (21.5) and the plate pulse is gone; auto-fit
at rest moves −19.7, −15.4, −9.9, −7.5, −5.0, −3.0, −2.0 … px a frame on the
moving tiles (the first tile within 0.02 px of monotone). Against master
(`jank-base1` vs `jank-fix1`): rest, every stare, enter and exit shots equal
(max 1 level); the sweep's zoom ramp within 3 px at matched times (end
1658/1659); all 22 tooltips equal.

**Rig:** `parity/drive.py` step `zoomenter`, and the adapter's
`frames_start` / `frames_stop` (sampled on `afterAnimating`, the state that
renders: a `FrameAnimation` of its own ticked before the zoom's and recorded
frames never shown).

**Not covered:** the headless output runs at 60 Hz; 120 Hz is judged live. At
rest the plate still eases a step itself (τ 29.4 ms) against the row slide's
220 ms curve, a few px ahead for about 100 ms, as before.

**Live (user, 2026-11-25):** "Absolutely perfect."

## Menus at the row's ends, and flicker at auto-fit capacity — 2026-11-25

Two user nits.

- With magnification off, the icon menu of the first (or last) icon sat well
  inward from the screen edge, and its arrow did not point at the icon's
  centre.
- With auto-fit on and the dock at capacity, some icons flickered, seen on
  the end icons.

**Menus, measured** (parity rig step `menuedge`, `RIG_KVANTUM=1` for the
user's Rancho theme, auto-fit at `icon_size` 96, runs `menuedge-base3-*` /
`menuedge-fix3-*`): Rancho's `menu_shadow_compositor` gives the pointed root
a shadow margin of 74 px (radius 64 + y offset 10). The helper clamped the
root's surface, margin included, to the screen. So the body stopped 74 px
from the screen edge (spec in `docs/context-menu.md`, "Optional root menu
arrows"). With zoom off, Finder's centre was at x 67, and the pointer stopped
at the body's corner near x 102. Zoomed, the live centre (124) lay inside
that limit, which is why it looked right. The right end was the same (body
right at 1846, the last tile's centre at 1853).

**Menus, fix** (`menu/main.cpp`): the body keeps its clearance from the
screen's sides and top, and the surface's layer-shell margin goes negative
(clearance − `shadowDepth`). KWin takes the negative margin. Measured first
at the old 4 px clearance (`menuedge-fix3-*`): the body at x 4 with zoom off,
and the pointer on the first and last tiles' centres. Middle menus were
unchanged, docked matched floating, and arrows off (no shadow margin) was
unchanged, its body already at 4. The user then asked for 10 px of clearance
(`menuedge-fix10-*`). With arrows on, the bodies span 10–270 and 1650–1910,
and the pointer is still on both end tiles' centres. With arrows off, the
menus sit 10 px in. A submenu still opens 20 px inside the root's body edge, as
before.

**Flicker, measured** (rig step `fitcap`: per-frame poses at rest, slow
sweeps over each end, the Loose app entering and leaving at rest and zoomed;
run `fitcap-1`):
- Through an auto-fit ease at rest, the end tiles went back and forth: the
  first moved +1.97, −0.50, +2.81 px, and other tiles −4.51 then +0.18 px.
  A temporary log on `onRowCxChanged` showed why. The frame after the new
  tile arrived brought a new row array (the new window taking focus) while
  the base eased. A new array counted as structural, so that frame's ease
  step (−13.96 px) went into a fresh 220 ms slide, which then ran out of
  step with the ease. End tiles carry the most of an ease (±n/2 × Δbase), so
  they wobbled most. At its end the ease also rounded `rowCx` back in one
  frame (124.5 to 125; float noise kept that frame from counting as a slide).
- With the pointer parked, any task update flashed every magnified icon. Rig
  step `stareupdate` shows it: a window retitles every 400 ms, and the icons
  swapped from the exact stare raster to the mipmapped one and back for 1–2
  frames each time (14 swaps per tile in 3 s). Cause: `publish()` wakes the
  zoom loop with `schedule(true)`, which cleared `settled` even when the pose
  did not move. This is not specific to auto-fit.

**Flicker, fix.**
- `shell.qml` `onRowCxChanged`: the ease's own step (`−icons × Δbase / 2`)
  passes through. Every other change of `rowCx` slides: a tile entering or
  leaving, and the rounding leaving or returning round an ease. A new array
  alone is no move.
- `Magnifier.qml`: a row wake keeps `settled` until a frame's pose differs
  (`lib/zoom-row.mjs` `samePoses`, tested).

**Measured after** (`fitcap-fix2`, `stareupdate-fix1`):
- Through the ease at rest, no tile reverses beyond the device snap
  returning at the ease's ends (≤ 0.33 px). The 0.5 px rounding now slides.
- Retitles under a parked pointer: no raster swaps.
- Zoomed enter and exit: no stare flip after the pose settles. The
  reversals there (the exit's contraction, then the fit regrowing under the
  pointer's spread) match master's.
- Against master (`edge-base1` / `edge-fix1`, snapshot config): rest, every
  stare, and the enter and exit shots are equal (max 1 level). The zoom ramp
  is within 8 px at matched times (same-code runs differ 3–4 px), and all 22
  tooltips are equal.
- Auto-fit pair (`edge-basefit1` / `edge-fixfit2`): equal, except
  `enter-00`, which also differs between two runs of the fix (the held enter
  does not hold the auto-fit ease). Ramp within 6 px.

**Rig:**
- `parity/drive.py` steps `menuedge`, `fitcap` and `stareupdate` (explicit
  only).
- `RIG_KVANTUM=1` copies the user's `kdeglobals` and Kvantum themes into the
  dock's config. Without it the helper's menus render in the platform style,
  with no root shadow margin.
- `fixture-window.py --retitle MS`.

**Open:**
- With arrows on, a submenu at the row's right end slides over the root
  instead of flipping to its left (master does the same; with arrows off it
  flips). See `docs/context-menu.md`.
- The rig's blur fills the root's whole shadow margin (the rig's Better Blur
  DX copy). The live dock does not.
- The device snap still returns in one frame at an ease's ends (≤ 0.33 px).

## End icons flashed on an unpin at auto-fit capacity — 2026-11-26

The user corrected nit 2 above. The icons that flashed were the last one or
two on the right, when something was unpinned from a dock at auto-fit
capacity. The fixes above are separate and stand (user, 2026-11-26).

**Measured** (rig step `unpincap`: an idle middle pin, then a running pin,
each unpinned through its icon menu; per-frame raster states from
`raster-diag.patch`; runs `unpincap-2`/`-3`): on the frame after an idle
unpin, the last two icon tiles drew no raster at all. They were the
"2024-08" folder and "Traysh", with the separator between them. Their rest
and zoomed rasters were both loading, with no earlier image kept. The source
URLs were unchanged. Every other tile right of the unpinned one also
reloaded its rest raster, but kept painting its last image.

**Cause:** a temporary `onGroupChanged` log (`unpincap-4`) showed every tile
right of the change reading its right neighbour's group for one binding
pass. The delegate read its slot from `tileSet.slots` and its group as
`displayTiles[slot]`. Both derive from the one `row`, but they are notified
separately, so `group` re-ran with the old slot. A tile shown the separator,
or a slot past the row's new end (the fallback group), got an empty icon. Its
image went Null and forgot it had an image, so the reload drew nothing until
the image was ready. The others swapped to a neighbour's icon and back:
wasted reloads, no gap. A running pin's unpin moves its tile to the row's
end, and it shows the same wrong reads.

**Fix** (`shell.qml`, the tile delegate): `slot`, `group` and `boxWidth`
each read `tileSet.row` in a single binding (`boxWidth` from the group's
kind, as `dock.widths` computes it).

**Measured after** (`unpincap-fix1`):
- No tile reads a wrong group; the log shows only the removed tile's
  teardown.
- No frame without a raster on an icon tile.
- The idle unpin's 21 rest-raster reloads are the auto-fit size change
  (68 to 72 px), each keeping its last image.
- Against master (`unpin-base1` / `unpin-fix1`: rest, stare, sweep, enter,
  exit, drag, input): shots equal except the input step's four after the
  middle-click launch, where only the launching Zed tile differs, caught at
  another bounce phase (live motion). Zoom ramp within 2 px; all 22
  tooltips equal.

## Peak zoom shrank as it settled at auto-fit capacity — 2026-12-03

User nit: with auto-fit on and the dock at capacity, scrub along the icons
and stop on one at peak zoom. A moment later the icons shrink by a px or
two.

**Measured** (parity rig step `peaksettle`, below; `VARIANT`
`layout.auto_fit_icons=true;layout.icon_size=96;layout.max_zoom=2.2` at 1.5,
which fits 64 without the Loose app and 61 with it; run
`peaksettle-base1`). Each tile's drawn raster rect was logged in device px
on every frame, across the settle.
- At 61 the hovered icon drew 202.4 device px while moving, then the stare
  raster swapped in at 201. It lost 1.4 px, all off its top (the bottom
  holds). Every magnified tile shrank, by 0.23 to 1.4 px. At 64 the change was
  −0.2 to +0.64 px, which is rounding.
- At 61 every raster's bottom sat on a half device row (450.5), at rest and
  in the stare.

**Cause.** At 1.5, an odd base is not a whole number of device px (61 is
91.5). The face is drawn from the rest raster's size, `round(base × dpr)`
(92), times the zoom. The stare was sized `round(base × zoom × dpr)`, which is
smaller by half a device px times the zoom. The handoff's leads did not hold:
`fit` is exactly 1 at rest, and the base is already the fitted size. The
same half px put the faces off the grid. The rest snap put the BASE box's
top and left on whole device px, so a 92 px face in a 91.5 px box hung a
quarter px left and a half px below the grid. Rest and stare icons were soft
at odd fitted sizes.

**Fix.**
- `DockTile.qml`: the stare is `round(faceDevice × zoom)`, the drawn face's
  size. The full-zoom mipmapped raster is sized from `faceDevice` too.
- `shell.qml`: the rest snap puts the face's left edge and bottom on whole
  device px, not the box's top and left (`faceInset`). Where the base is a
  whole number of device px the two are the same, so even sizes at 1.5, and
  every size at whole scales, are unchanged. The user chose this as part of
  the slice.

**Measured after** (`peaksettle-grid1`):
- At 61 the settle changes the size by −0.44 to +0.43 px. At 64 it is
  unchanged.
- Rest rasters at 61 are 92 px wide, with the left edge, top and bottom on
  whole device px. The stares are on whole device px, and the bottom does
  not move at the settle.
- Through the auto-fit ease to 61 and back (`settle-fixfit1`), the icons'
  bottom stays on its device row.
- Against master, default snapshot config (`settle-base1` / `settle-fix1`:
  rest, every stare, enter, exit and zoomenter): shots equal, max 2 levels.
  The sweep's trace differences are timing; the code is the same at this
  size.
- Auto-fit `fitcap` (`settle-basefit1` / `settle-fixfit1`): held shots
  equal. Reversals over 0.34 px per tile: enter at rest 0 and 0, enter
  zoomed 14 and 13, end sweeps 21/1 and 21/2.

**Rig:** `parity/drive.py` step `peaksettle` (explicit only): scrub at
400 px/s and stop on a middle and a near-end tile, without and with the
Loose app; frames from the scrub through 1.5 s after. Apply
`parity/peak-settle-diag.patch` to add each tile's drawn raster rect
(`d`: stare, zoomed or rest raster, device px) to the frame log; revert it
with `git apply -R`.

**Live, release 157 (user, 2026-12-03):** "All fixed."

**Follow-up, the ease's first frame (release 158).** Through an auto-fit
ease the face was drawn as the new size's face times `fit` (the eased base
over the new base). Where the old or new size is odd at 1.5, the first frame
was half a device px off the face drawn at rest. 64 to 61 went 96, 96.52,
95.15 … 92, and 61 to 64 went 92, 91.5, 92.87 … 96. This was so before
release 157 too. `shell.qml` `faceFit` now takes the face's ratio to its box
from the ratio drawn before the change to the new size's, on the ease's
progress, as the plate's width does. A change during an ease starts from the
ratio drawn at that moment. The tile's box still follows `fit`. Measured
(`easeface-fix1` against `settle-fixfit1`, with `peak-settle-diag.patch`):
64 to 61 now goes 96, 94.79, 93.79 … 92, and 61 to 64 goes 92, 93.22 … 96.
Each tile's size reverses once in the enter-and-exit trace (shrink, then
grow), where it reversed twice before. Tile motion and held shots are as
before. Live, release 158 (user, 2026-12-03): the ease feels as before.

## The fallback letter shook under the zoom — 2026-12-03

User nit: an app with no icon gets the fallback tile, a translucent rounded
square with the name's initial. While the zoom moved it, the initial
visibly shook. As on the page, the square grew with the face and the letter
kept its 20 px.

**Measured** (parity rig step `letterzoom`, `VARIANT` `layout.max_zoom=2.2`,
a window of an app with no icon; a temp diag logged the letter's and its
square's centres in device px; run `letter-base1`): through a slow scrub,
the letter's centre sat 0 to 1.5 device px off the square's centre, and it
moved by up to 1.4 px (0.45 on average) between frames.

**Cause:** the letter was centred with `anchors.centerIn`, which rounds to
whole logical px (1.5 device px at 1.5). The square grows up from its
bottom, so its centre moves smoothly, and the letter followed it in whole-px
steps. It was also drawn with `NativeRendering`, which snaps glyphs to
pixels.

**Fix** (`DockTile.qml`): the letter tile is now drawn in the art, so the
zoom scales it as it scales icon art: square, 12 px corners and letter. The
user chose this over keeping the letter's size. The letter is centred
explicitly, without rounding. It is drawn as outlines (`CurveRendering`,
unhinted), as the badge's count is, so the scale keeps it sharp. It fades
with the art when a stack opens. The cost is one glyph's outline geometry,
built when the text changes. The zoom is a GPU transform, with no layout or
glyph work per frame.

**Measured after** (`letter-fix1`): the letter's centre is on the square's
centre in every frame (0.00 device px), and the letter stays 0.225 of the
square's width at every zoom. At rest the tile looks as before. At peak
zoom the letter and the corners are scaled.

**Live, release 159 (user, 2026-12-03):** "Perfect. On point."

## Short names' tooltips — 2026-12-05

User nit: tooltips of one- or two-letter names had an odd pill shape. The
tooltip is as wide as its name plus padding. The helper
(`surfboard-tooltip.rs`, `ArrowCurve`) fits the arrow and its shoulders
under the straight run between the body's corners. A narrow body squeezes
the arrow (its half is capped at 0.22 of the body) and drops the shoulders.
With the user's glass tooltip (radius 16), "Z" came out 45 px wide, a
circle with a spike.

**Fix:** `lib/tooltip-shape.mjs` `tooltipMinWidth` (tested in
`stacks/dock-tooltip-shape.test.mjs`): the narrowest box that keeps a
straight run of the arrow's full width under the corners. That is the half
and the shoulder on each side, plus the helper's 2 px clearance. It also
keeps the half whole (at most 0.22 of the body). Without an arrow it keeps
a run as long as the corner radius. `Tooltip.qml` widens short names to
it, and the name stays centred. For the user's settings the minimum is 62
px. With the defaults it is 37, which no name in the rig reaches.

**Measured** (parity rig step `shorttip`, the user's tooltip settings in
`VARIANT`; runs `shorttip-base1` / `shorttip-fix1`): "Z" 45 to 62 px,
"Go" 55 to 62, "Zed" 62 and "Visual Studio Code" 163 unchanged. The
shots show the arrow with both shoulders under a flat run.

**Live, release 164 (user, 2026-12-05):** fixed.

## Risks and open questions

- **SVG rasterizer differences** (resvg vs WebKit's Skia). The 512 px → 100–180 px
  area downscale should mask them. Slice 1 diffs this.
- **Text rasterization** may not match pixel for pixel.
- **Quickshell 0.3.0 and Qt 6.11.1 are pinned.** The stacks helper has a
  history of teardown crashes, so the always-on dock needs supervision and a
  clean restart.
- **Input workarounds need a re-check under Qt.** The held-button rule (a
  native menu gets no pointer input) is protocol and stays. The GDK- and
  WebKit-specific hover workarounds need checking again. These are the host's
  ZPR-29 silhouette test on raw motion, and the WebKit mouseleave delays it
  covers.

## Fix in the port (user, 2026-10-31)

Behaviour of the current dock that the port changes on purpose. These are not
fixed in the WebKit build. The first three are implemented in slice 3, the
last in slice 5 (see their logs).

- **A launch keeps bouncing after its process ends.** The user confirmed this
  live on 2026-10-31.
  - Only a quick non-zero exit ends a launch early: the host's early-exit
    notice (`src/launch_watch.rs`, [launch-early-exit.md](launch-early-exit.md)).
  - Exit 0, a signal, or any exit after 10 s say nothing to the frontend, so
    the icon bounces until the 15 s launch timeout (`App.svelte:2877`).
  - In the parity rig, killing the launched process left the bounce running
    to the timeout.
  - Port: end the launch when the launched process or unit ends, whatever the
    result. Notifications keep their current rules.
- **The bounce does not land when a launch times out.** The timeout drops the
  bounce class without the linger that the window-appeared path uses
  (parity open question 17), so the icon can snap to rest. Port: every end of
  a launch (window, process end, timeout) lands through the linger, finishing
  the current arc.
- **Auto-fit resizes stutter** (user, 2026-10-31). With Auto fit on and the
  dock full, a newly launched app enters as a new tile and the icon size
  drops to fit. The change is visibly stuttery. Likely contributors, from
  reading the code and not measured:
  - The fitted size is a derived integer (`App.svelte:838`, `fitIconSize`), so
    the whole geometry jumps in one frame instead of easing.
  - The size change starts a new raster ladder, and every rung is re-warmed
    after `RASTER_SETTLE_MS` (`App.svelte:1500`).
  - The window height depends on the icon size (the drag headroom term), so
    each fit change also re-sends `layout` and resizes the surface.
  - The counts include exiting tiles (parity 1c), so a closing app resizes
    again when its exit ends.

  Port requirement:
  - A fit change eases icons, row and plate together at display rate, running
    alongside the entering or exiting tile's own animation.
  - No re-raster hitch: textures scale on the GPU while easing, and exact rest
    rasters swap in after it settles.
  - The surface is sized from the configured, unfitted icon size, so a fit
    change never resizes it.
  - Duration and curve start from the row slide (220 ms,
    `cubic-bezier(0.22, 1, 0.36, 1)`); the user judges them live.
  - Parity for this item is "smooth", not "same as WebKit".
- **A bouncing icon races its row through a hide or reveal** (user,
  2026-10-31, under hide/reveal spam). The page's hidden track scales a
  clearance at the live zoom by `(1 − p)`. With the zoom arming under the
  pointer, that clearance triples mid-reveal (30 → 107 px at a maximum
  zoom of 2): the icon drops while the row rises, then rushes up.
  - Port: the track is linear in each ramp's progress, from where it was to
    where the ramp must end.
  - Its lengths are the exact hop heights read from the launch keyframes.
