# High-refresh (120Hz) rendering

> History: this covers the WebKit surfaces. Package release 85 deleted the
> WebKit dock, and release 101 deleted the WebKit Settings and
> `src/monitor_shim.rs`; read file references here at commit `8b994a4`.

How the dock went from a hard **60fps** ceiling to riding the display's real
refresh rate (**~120fps**), and why the fixes look the way they do.

## Symptom

Icon magnification felt like it wasn't hitting the panel's 120Hz — the odd frame
drop, never quite fluid. Profiling showed it was pinned at a *steady* 60fps, which
is the tell of a hard cap, not sporadic overload.

## How we measured

`App.svelte` ships a dev profiler (kept in-tree while the dock is in development;
see `window.__magProfile`). It drives the **real** magnify path with a synthetic
cursor sweep and records:

- **inter-frame `dt`** — rAF is vsync-locked, so a `dt` spiking past the 120Hz
  budget (8.33ms) means that frame's work overran and a vsync slot was missed.
- **`recompute` self-time** — the JS cost, measured separately.

A tiny `recompute` with large `dt` spikes localizes cost to render/composite, not
JS. Run it from the icon-webview inspector console (right-click a gap → Inspect):

```js
__magProfile()                 // full path
__magProfile({ ipc: false })   // webview render only (host IPC muted)
__iconShadow(false)            // drop the drop-shadow filter, then re-run
```

Across every measurement, `recompute` was ~0ms — **the JS was never the
bottleneck.** Two separate ceilings were.

## Root cause 1 — WebKitGTK capped the whole webview at 60Hz

`recompute ≈ 0` yet a bare `requestAnimationFrame` loop with *no work* still ran at
60Hz, while GDK correctly reported the monitor at 120Hz. So the cap was inside
WebKitGTK, upstream of anything we render.

WebKitGTK drives rAF, CSS animations, and compositing off a UIProcess
`DisplayVBlankMonitor`. Its DRM backend
(`Source/WebKit/UIProcess/glib/DisplayVBlankMonitorDRM.cpp`) binds the monitor to a
DRM CRTC in `findCrtc()` by matching **physical size in millimetres** — exactly:

```
gdk_monitor_get_width_mm()/height_mm()  ==  DRM connector mmWidth/mmHeight
```

On this machine those disagree:

| Source | Physical size |
|---|---|
| GDK (from KWin's `wl_output`, normalized to the panel aspect) | **312 × 195 mm** |
| DRM connector eDP-1 (raw EDID basic-params, cm×10) | **310 × 200 mm** |

312≠310, 195≠200 → no CRTC bound → journal logs *"no drm node with CRTC found →
falling back to timer"* → the fallback is a **fixed 60Hz timer** that clamps
everything. (A second red herring, the `PreferPageRenderingUpdatesNear60FPS`
feature, also clamps to 60 and is disabled too — but the vblank timer was the
binding constraint.)

Note the EDID stores *two* physical sizes that differ: the detailed-timing image
size (312×195, which KWin/GDK report) and the basic-parameters cm size (310×200,
which the kernel exposes as the DRM connector's `mmWidth/mmHeight`). WebKit
compares the two, so they must agree.

### Fix 1 — make WebKit see the DRM value (`src/monitor_shim.rs`)

We interpose `gdk_monitor_get_width_mm`/`height_mm` process-wide so WebKit reads the
connector's **actual EDID basic-params size (310×200)** — matching the DRM node —
and binds the CRTC onto real hardware vblank. The value is read from
`/sys/class/drm/<card>-<connector>/edid`; it falls through to the real GDK value if
the EDID can't be read, so it's inert on machines that already agree.

Interposition mechanics:

- The functions are `#[no_mangle] pub extern "C"` in the dock binary. The
  executable is first in the dynamic global scope, so its definitions **preempt**
  libgtk's for WebKit's inter-library calls.
- `build.rs` adds `-rdynamic` (scoped to the `surfboard` bin) so those symbols
  land in `.dynsym` and are actually visible for preemption.
- `src/main.rs::unlock_high_refresh()` also disables the internal
  `PreferPageRenderingUpdatesNear60FPS` feature via the `webkit6` v2_46 feature API,
  so the page renders at the display refresh rather than a preferred-60 clamp.

Rendering stays on the render node (`renderD128`); only the **vblank source**
changes. (Forcing `WEBKIT_WEB_RENDER_DEVICE_FILE=card1` was a dead end — it moves
*rendering* onto KWin's DRM-master node and contends, dropping to ~30fps.)

## Root cause 2 — the drop-shadow re-rasterized every frame

With 120Hz unlocked, the per-frame budget halved (16.6ms → 8.3ms) and a paint cost
that had been hidden under the 60Hz cap surfaced. A bisection (shadow on/off ×
sizing method) isolated it:

| Condition | avgFps | dropped% |
|---|---|---|
| shadow + width/height (old) | 82.9 | 42.2% |
| shadow **off** + width/height | 117 | 2.6% |
| shadow + composite-scale | 119.7 | 0% |

The icon face animated its `width`/`height` each frame, which re-rasterized the SVG
and — the expensive part — **re-computed the two stacked `drop-shadow` blurs every
frame**. The shadow filter, not the layout, was ~40% of the drops.

### Fix 2 — rasterize once at max size, GPU-scale down (`App.svelte`, `.ico`)

The icon image + its shadow are now rasterized **once** at the fixed max-zoom size
(`--face-max` = `BASE × (1 + BUMP)` = 95px) and `transform: scale()`d **down** to the
current magnified size (factor always ≤ 1, so it stays crisp). No per-frame layout,
SVG re-raster, or shadow re-blur.

- `.icon-face` still tracks the visual size (width/height), so the badge, row
  spread, and enter/bounce/startup animations are untouched — the change is scoped
  to `.ico`.
- The shadow now scales *with* the icon. To keep the resting look identical, the
  dock-icon shadow uses `--ico-shadow-filter` (lengths pre-multiplied by `1 + BUMP`,
  cancelling the down-scale at rest); the drag follower keeps the unscaled
  `--icon-shadow-filter`.

### Fix 2a — the icons shimmered; canvas downscaling was why (2026-08-23)

Fix 2's parenthetical — *"factor always ≤ 1, so it stays crisp"* — was wrong. Thin
rims and 1px strokes sparkled and crawled at any icon size, with `<img>` and later
with `<canvas>` alike, while the same icon at the same size in a browser was clean.

Ground truth for this is not a formula, it is the engine itself: an `<img>` at the
target size uses WebKit's own image scaler and does not shimmer. Every candidate
below was rendered in WebKitGTK next to that `<img>`, same page, same frame, and
scored by RMSE over the rendered pixels (plus mean `|laplacian|` as a speckle
proxy — the `<img>` reads 17.8).

Two things were wrong, in this order of importance:

**1. `drawImage` is ONE bilinear resample, however far it shrinks.** Four taps. A
512px master drawn into a 120px canvas reads about a fifth of the source, so which
texels land in a thin stroke depends on the subpixel phase. `imageSmoothingQuality:
'high'` does not change it, and neither does `createImageBitmap`'s
`resizeQuality: 'high'` — byte-identical output. Building the mip by **averaging the
source area behind each destination pixel** (`areaResample`, separable, alpha-
weighted) is what matches the engine:

| how the 120px mip is built | RMSE vs `<img>` |
|---|---|
| one `drawImage` | 7.4 |
| mip pyramid, ≤2× per step | 3.3 |
| **area average** | **1.9** |

**2. Content finer than the size it is seen at aliases downstream.** The tile canvas
is a texture; the transform that shrinks it to the magnified size is a GPU bilinear
sample, four taps, and which taps land on a thin stroke depends on the subpixel
phase — which moves whenever the row does. So each tile paints from a rung of a
ladder (`lib/icon-raster.js`), sized in device pixels from resting size to full
zoom, 1.12× apart, and always the rung **at or below** its current size: the only
resample left is an upsample of at most 12%, which is a little softness and never
aliasing. Rest and full zoom land exactly on a rung, so both states you can stare
at are 1:1. At rest the box is set to the exact visual size too, which drops even
the upsample/minify pair; the `--face-max` box comes back for the magnification,
where per-frame layout would be the expensive thing.

Rungs are tracked **immediately in both directions**. Descending late is tempting —
it is only bookkeeping and it saves repaints — but during a cursor sweep a tile
that was big keeps its big texture all the way back down and is minified the whole
way, which is the artifact rather than an optimisation. A rung switch is a canvas
resize plus one `drawImage` from a mip that is already built: **0.011ms** measured,
so there is nothing to save. Sweeping the cursor across the row and sampling every
tile every frame (935 samples):

| | worst texture ÷ shown size | frames oversampled |
|---|---|---|
| before | 4.27 | 935 of 935 |
| after | 1.003 | 0 |

Rungs above resting are area-averaged at ~1.5ms each, which is a reveal's worth of
main thread if all 88 land at once, so only the resting rung is built with the
startup decode and the rest trickle in on idle callbacks.

End state, measured in the running dock against the `<img>` in the same frame:

| | RMSE vs `<img>` | speckle |
|---|---|---|
| before | 10.9 | 20.4 |
| after | 1.9 | 18.0 (`<img>` = 17.8) |

At full zoom the same comparison reads RMSE 2.5 against a 108px `<img>`.

**The zoom-out pulse.** Giving `.ico` its exact-size box at rest introduced a
one-shot grow: `.ico` still carried `transition: transform 110ms`, so the frame
`.dock.magnifying` cleared, the box snapped 108px → 60px in one style pass while
the transform still held the shrink-to-fit `scale(0.5556)`, and the transition then
eased the icon back up. Sampling the rendered width per frame caught it exactly —
`60.19 → 33.44 → 39.9 → 45.3 → 50.0 → 54.1 → 57.3 → 60`. The transform is constant
in the resting state, so that rule now carries `transition: none` and the hand-off
is one frame: `60.13 → 60.00`.

Fix 2's actual win is untouched: no per-frame `width`/`height` while magnifying, no
SVG re-raster, no shadow re-blur.

### Fix 2b — the shimmer that survived 2a: the fractional-scale composite (2026-08-23)

After 2a the icons still shimmered, and the tell was that an `<img>` in the dock
shimmered identically while the same icon in a browser at the same size was clean.
Whatever remained was common to every in-page renderer — so it was not in the page.

It was the composite. WebKitGTK 2.52 has no fractional-scale support: on this 1.5×
output GDK reports surface scale 1.5, the page rasters at `devicePixelRatio = 2`,
and GTK bilinear-composites the whole page down by 0.75 — one more four-tap,
phase-dependent resample, *outside* the page, on every frame. A browser on the same
output rasters at a true 1.5 and never pays it. 2a carefully built mips that were
exact on the device grid — which is precisely "content finer than the grid it
lands on" for that downscale: of every 4 device pixels only 3 reach the screen.

The fix keeps the mips SIZED on the device grid (so at rest they still land 1:1 in
the page buffer and WebKit itself never resamples them) but BUILDS them
band-limited to the output grid: `areaResample` gained a `footprint` — each output
pixel's averaging window is widened by `deviceScale / outputScale` (4/3 here)
while the sample spacing stays put. Detail the screen cannot show is averaged away
once, at build time; the composite downscale then has nothing to speckle. When the
grids agree the footprint is 1 and the whole thing is byte-identical to 2a.

The page cannot see the real output scale (`devicePixelRatio` is the integer
ceiling), so the host pushes it: `push_output_scale` reads
`gdk_surface_get_scale()` (gtk4 `v4_12`) and ships it with the Ready batch, plus a
`notify::scale` hook for display-settings changes. No host push (browser dev) →
footprint 1, nothing changes. Because the band-limit is baked into the mips'
pixels, the footprint is part of the mip cache key and a push sweeps and rebuilds
the lot — in practice once, right after startup.

Alternative rejected: sizing the rungs on the output grid (75px for a 50px icon).
It kills the speckle just as well but pays bilinear twice — WebKit upsamples the
75px texture 4/3 into the page buffer, GTK downsamples 3/4 — and the round trip
visibly softens fine detail (ghostty's terminal-grid texture dissolved). The
footprint build keeps the one unavoidable resample and nothing else.

Measured on physical-pixel screenshots (spectacle) of the running bundle, synthetic
thin-stroke tile + kate + ghostty at 50px: static speckle (mean |laplacian|)
50.4 → 44.8 / 16.2 → 15.0 / 31.5 → 29.5, and the gridlines render at uniform
weight instead of the patchy light/dark crawl. Rig: scratchpad `rig/boot.py` —
loads the real dist over http, pushes pins via `__dock.*`, A/Bs by calling
`__dock.setOutputScale(1.5)` at runtime.

### Fix 2c — the shimmer came back after the first magnification (2026-08-23)

With 2b in place a cold-booted dock rested clean — until one zoom. Back at rest
the tiles shimmered again, milder. The rig reproduced it with synthetic pointer
sweeps, and the diagnosis eliminated everything reasonable first: the DOM at
post-zoom rest is identical to cold rest (box, transform, `magnifying` class,
canvas backing px, which mip painted — all dumped and equal), and the canvas
CONTENT is byte-identical (hashed). Same element, same bytes, different screen
pixels: the difference lives in WebKit's compositing of the element.

The animated per-frame transform of the ramp promotes the tile canvas into a
state WebKit keeps after the animation ends, and that path puts the texture on
screen visibly crisper than the cold path — which un-does exactly the band-limit
2b built into the mips, so the GTK downscale speckles the strokes again.

Fix: when the ramp hands the row back to rest (`magnifying` true → false), one
rAF later every tile canvas gets `display: none` → one batched forced reflow →
`display: ''`, all inside a single style pass. No hidden frame is ever painted
(the toggle happens between frames), but the element's layer is rebuilt from
scratch and comes back on the cold path. Verified pixel-exact: post-zoom rest
diffs 0.00 mean / 0 max against a never-zoomed dock in physical-pixel
screenshots (`rig/boot2.py` — synthetic sweep between two rest captures; also
how the clone-replace and display-toggle candidates were measured before one
became the fix). A canvas backing-store resize does NOT reset this state — the
zoom's own rung switches already resize 116 → 100 on the way out and the crisp
state survived that.

### Fix 2d — the shimmer during a PAUSED magnification (2026-08-23)

Rest was now clean at both ends, but holding the cursor mid-zoom boiled the thin
strokes — and only while holding: keep the mouse moving and nothing shows. A held
pose parks most tiles BETWEEN rungs (the rig measured upsample factors 1.01–1.11
across the row), so each texture is fractionally GPU-upsampled and then composite-
downscaled, and the leakage of that interpolation is phase-sensitive. The rig's
perfectly-still hold renders a bit-static screen (consecutive shots diff 0.000) —
the boil needs the phase to MOVE, which is exactly what a human hand resting on a
mouse does: micro-jitter re-renders the same aliasing-prone pose at a slightly
different subpixel phase several times a second.

Fix: an idle refine pass. When the envelope goes fully quiet while magnified
(`zoomAmount === zoomTarget === 1`, shapes settled — the exact condition under
which the recompute loop stops scheduling itself), a 90ms timer re-rasters every
tile at its EXACT shown device size, floor'd (never a fractional minify): upsample
factor 1, the same one-resample chain the resting state gets. Exact rung sizes
reuse the cached mip (rest and peak zoom); arbitrary hold sizes build one-off from
the master and are deliberately NOT cached — they'd silt up the mip cache with
every pause position.

The part that actually kills the boil is the hysteresis, in BOTH the per-frame
sync and the refine pass itself. Without it in the refine pass, every tremor lull
re-rounds the shown size to a ±1px different raster and rebuilds — which is the
boil again, at the lull rate (first tremor rig run caught exactly that: backings
flapping 178→177→178). With it, a refined tile survives tremor untouched — the
tremor rig holds backings constant across the whole jitter sequence — and only a
real move (crossing the slack) rejoins the ladder on the next sync.

The slack is proportional, not fixed: `refineSlackFor(shown) = max(2.5px,
2% of shown)`. What the eye tolerates is the RELATIVE scale error of showing a
u≠1 texture — 2% reads as nothing — and the original fixed 1.5px let small tiles
cross (and pop rung→exact→rung) several times over a slow deliberate drift that a
big tile absorbed entirely; fine-detail and oblique-line icons made each pop
visible. The whole range stays far under the 12% rung step. Slow-drift rig run
(12 css px over ~3s): the barely-changing tile held its refined raster
throughout; a genuinely growing tile rode the ladder mid-drift and re-refined at
the new pose — two content switches where the fixed slack produced four to six.
Rig: `rig/boot3.py` — sweep, hold, sample the held state twice, then a tremor
loop or slow-drift sequence with state+screen sampling.

### Fix 2e — the rest state parked off the device-pixel grid (2026-08-26)

With size handled (the resting rung is exactly `round(BASE * dpr)`, one ~1:1
resample), the last variable is PHASE. The centring chain above the canvas —
`--tx` emitted to two decimals, then two `left: 50%` + `translate(-50%)` hops of
fractional widths — sums to a fractional device offset, different per tile. A
texel bilinear-sampled at phase 0.5 lands half-bright across two pixels; strokes
at the art's Nyquist limit (~1 device px) modulate with that phase, so
byte-identical icons rest at different sharpness, and any subpixel motion of the
row (every tile's `--tx` moves during a magnification) re-rolls the phase per
frame — which is shimmer with no scale change at all.

Fix: measure, don't derive. When the row settles at rest (160ms after the last
geometry trigger — outlasting the 110ms return-to-rest ease; deferred again if
a visibility slide is still in flight), `snapRestPhase` reads each canvas's
`getBoundingClientRect`, takes the fractional part of its device-pixel corner
AFTER subtracting the snap the rect already carries, and stores the correction
ABSOLUTELY (`--snap-x/y`) — each measurement replaces the last, keeping the
offset bounded to half a device pixel forever. (Incremental corrections plus
occasional mid-animation reads random-walked the row whole pixels off the
plate over a long uptime.) The vars are
carried by BOTH `.ico` transforms — only rest needs the phase, but if the
magnifying transform dropped the vars, the rest↔zoom handoff would be a
one-frame sub-pixel jump per tile (user saw it as a snap at ~95% of the
zoom-out). Corrections are ≤0.5 device px —
invisible as movement, decisive for phase. Measurement subsumes every fractional
source in the chain, present and future, which is why it beats rounding each
contributor. Mid-bounce tiles are skipped (their rects are transient; a bounce
ends where it started, so the pre-bounce snap stays valid).

| | avgFps | dt p50 | dropped% | recompute |
|---|---|---|---|---|
| Start (60Hz hard cap) | 62 | 16ms | 99% (vs 120) | 0 |
| After vblank fix | 87 | 10ms | 37% | 0 |
| After paint fix | **111** | **9ms** | **8%** | 0 |

Magnify `p50` now equals the bare-rAF `p50` (9ms) — **zero paint cost over
baseline**. The residual ~8% drops are the webview's own vblank/compositor jitter
(the empty rAF loop already spiked to 21ms), inherent to the non-DRM-master vblank
wait on this WebKitGTK/KWin setup. That's the platform ceiling; the frontend is
extracting all available headroom.

### Fix 2f — the counter badge joined the contract (2026-09-05)

When the window-count badge was made to magnify with its icon, the first cut gave
it its own box: a `--base`-sized wrapper scaled UP by the live zoom
(`scale(--icon-zoom)`, 1 → 1+BUMP) on a `will-change: transform` layer. That is
precisely the upsample Fix 2 exists to avoid — the pill and its 1px ring rasterize
once at rest size and the compositor stretches that texture — and it read as a
visibly soft badge the moment the icon grew.

The badge now uses the same two vars as `.ico`: a `--face-max` box whose interior
metrics are pre-multiplied by `--badge-mul` (`1 + BUMP` while magnifying), scaled
DOWN by `--ico-scale`. `FACE_MAX * scale / (1 + BUMP) == BASE * scale`, so the
geometry is unchanged — the pill, its type, its border and its corner offset all
still grow with the icon on one compositor transform, off the existing envelope
sample, with no second clock and no per-frame relayout. At rest it drops to the
`--icon-size` box with no scale, the same one-resample path `.ico` takes, and
`snapRestPhase` writes the tile's measured `--snap-x/y` onto the badge as well:
it is a sibling box with the same `left: 50%` / `bottom: 0` anchor and the same
resting size, so it shares the fractional phase the correction cancels.

One trap on the way: the badge was first given `.ico`'s `transition: transform
110ms ease-out` without also being added to the `.dock.magnifying` list that
switches it back off. Live, that transition wobbled the badge as the ramp started
(the rest->magnify flip retargets its scale from 1 to `1/(1+BUMP)` over 110ms
while the box resizes in one frame) and left it visibly trailing its own icon
while scrubbing across the row — the same ~62ms first-order lag the `.dock.magnifying`
comment describes, seen in isolation because only one element had it. The badge now
declares no transition at all; the reorder/enter/leave easing it actually wants it
inherits from `.icon`. Note that `.ico`'s own `transition` declaration has been
inert since Fix 2e added the resting rule — both states now override it.

### Transition raster scheduling (2026-09-16)

The quiet-refine timer previously survived resumed pointer motion and zoom-out.
It could resample several icons together while the envelope was still moving.
Scheduling a zoom frame now cancels that timer and invalidates pending refinements;
a tile is marked refined only after its raster actually paints.

The initial fix queued cold zoom mips and exact-size refinements one per idle turn.
Live feedback confirmed the stutter was gone, but exposed sequential sharpening
and resting neighbours that still shimmered. Resampling now runs in a worker,
using the same area-average algorithm and uploading each master only once. The
idle queue remains as a fallback if the worker is unavailable. Cached rung swaps
and the initial resting raster remain immediate.

Refinement starts 16ms after settling and publishes the ready pose together.
Per-canvas request versions prevent an older ladder request from overwriting a
new exact raster; pending refinements no longer claim an unpainted size. Icons
at scale 1 retain their resting CSS box even while neighbours magnify. The
footprint is captured with the mip cache key so delayed builds cannot mix
display-scale settings. Tests cover queue admission, worker source reuse,
out-of-order replies, and worker failure.

Live verification (2026-09-16): the user tested the final worker implementation
in the running dock and reported: "Verified and its flawless." This confirms
the reported enter/leave stutters, visible delayed sharpening, and resting-icon
shimmer are resolved in that session. All 15 frontend test files and the
production build also pass; no new numerical frame-time measurements were taken.

For future changes, preserve both sides of this fix: expensive resampling must
stay off the animation thread, and scale-1 neighbours must keep their resting
rendering path. Merely deferring all raster work until idle removed the stutter
but introduced visible sharpening, so that is a fallback, not the preferred path.

### Scrub-to-hold quality tuning (2026-09-16)

After verifying the worker fix, the user noticed a smaller shimmer just as
scrubbing stopped while magnified. The moving raster can be coarser than the
exact-size held raster, so their handoff remains a possible source of the change.
The raster ladder now uses 6% steps instead of 12%, reducing that quality gap
while preserving worker resampling, the exact held raster, and its tremor slack.
This increases cached rung count, warm-up work, and cached raster swaps during
zoom; it does not change zoom timing or add per-frame resampling on the main
thread. Live verification (2026-09-16): the user confirmed the 6% version looks
crisper and higher fidelity while remaining "buttery smooth" on their setup.
All 15 frontend test files and the production build pass. Tests also cover the
6% quality bound with pixel rounding and forward progress for tiny raster sizes.

### Launch bounce follows zoom (2026-09-16)

The default bounce now uses `27 * (1 + (zoom - 1) * 0.5)` pixels of rise:
27px at rest and 37.8px at 1.8x zoom. Full proportional scaling felt too intense
in live testing; half-strength zoom growth preserves the resting feel while
giving magnified icons more lift. The existing duration and easing remain intact.
The same rise calculation informs hidden-dock clearance and surface headroom.

The animation still drives a transform on the existing bounce wrapper, with no
new animation loop or image resampling. GPU compositing is intended, not a
guarantee of presentation timing. All 15 frontend test files and the production
build pass; the user verified the tuned bounce and reported it "Feels perfect
now." No dedicated frame-time measurements were taken for this change.

### Outer-envelope raster handoff (2026-09-17)

Review of residual shimmer at the envelope edge found two gaps: any scale above
exactly 1 switched to the max-size CSS box, even for invisible growth, and the
refinement tolerance could retain a 102px texture on a 100px icon while another
icon kept the dock magnified.

The resting CSS path now uses per-icon hysteresis in device pixels: enter within
0.5px of resting size, leave above 1px of growth. Visual sizes and row positions
still follow the continuous envelope. Sync and quiet refinement share an
asymmetric retention rule: keep the existing growth slack, but permit at most
the ladder's 0.5px rounding margin when shrinking; at resting size require the
resting raster. No new animation loop or forced layout was added.

Regression tests cover the actual falloff near its boundary, threshold hysteresis
at multiple sizes/scales, oversized resting textures, and growth versus shrink
tolerance. All 15 frontend test files and the production build pass. Live
verification (2026-09-17): the user repeatedly stress-tested the dock and reported
crisp icons across their usage scenarios while remaining buttery smooth. No
dedicated frame-time measurements were taken for this patch.

Per-icon pixel alignment and WebKit layer cleanup remain deferred; their existing
whole-dock rest guards are unchanged. This is a potential contributor to investigate
if artifacts recur while one icon stays zoomed and neighbours settle, not a
confirmed remaining visual defect. Avoid adding positional snapping or forced
layout during zoom without a reproducer. The current tradeoffs are bounded CSS
box resizing near rest and earlier raster replacement when shrinking; neither
adds a cache or animation loop.

Follow-up: the [isolated neighbour-cleanup investigation](neighbour-cleanup-investigation.md)
measured a small alignment difference, but stationary holds were pixel-stable
and per-neighbour layer resets made no difference in WebKit snapshots. Production
cleanup behavior remains unchanged; see that report for reproduction and limits.

### Translucent icons doubled at the end of a zoom (2026-09-25)

The user's screen recording (a 120 Hz Spectacle capture on a flat green
wallpaper) showed every translucent canvas icon turn nearly opaque for about four
frames as a zoom returned to rest, then snap back. The folder icons and the stack
close arrow were affected. The CSS-only fallback tile and all opaque icons were not.

Cause: WebKitGTK composites a 2D canvas on the GPU only when its area exceeds
128x128 device px (measured: 128 stays software, 129 goes to the GPU). At DPR 2
the zoom rungs from 134 px up are GPU canvases; the 126 px rung and the 100 px
resting raster are software. When a zoom-out shrinks a GPU canvas across that
line, WebKit paints the new software canvas but keeps the old GPU layer
composited under it until the layer is rebuilt. Before this fix, the only rebuild
was the relayer one frame after `magnifying` ends. Opaque icons hide the double
draw; translucent ones read at roughly twice their alpha. Growing never triggers
it, and at 1x output every rung is below the line, so it never occurred there.

Fix: `paintIconCanvas` rebuilds that one canvas's layer in the same task as a
shrink across the line (the same display toggle the relayer uses, then a
repaint), so no doubled frame is ever painted. It runs once per icon per
zoom-out. GPU canvases are otherwise unchanged.

Rejected alternative: `willReadFrequently: true` keeps every tile canvas on the
software backend and also removes the doubling. But mid-zoom, WebKit then paints
the canvas into the layer at the full-zoom box size before the GPU scales it,
adding a resample. The user saw that as slightly softer icons and steadier
scrubbing. At a pinned partial-zoom pose it changed about 3,400 px and cut the
mean Laplacian edge energy from 29.0 to 24.0; rest and full zoom were unchanged.

Evidence, in the ignored `build/icon-flash-review/`: `capture_dock.py` runs the
real bundle in a headless KWin with a 1.5x virtual output (DPR 2), emulating the
host through `window.__dock`. It records WebKit's composited frames through a
GTK `WidgetPaintable`, alongside raster, resting-mode, magnifying and relayer
events. Return-to-rest peak alpha of the arrow tile's interior, with rest at 152:
193.3 originally, 153.0 with the targeted rebuild. Frames at pinned partial zoom,
full zoom and rest are pixel-identical to the original build (zero differing
pixels over three cycles each). A single-canvas rebuild measured under 1 ms
(WebKit's timer resolution). `page2.html` isolates the mechanism. The harness
measures WebKit's output, not KWin's final composite.

Performance check (2026-09-25, `capture_perf.py`, frame capture off): a 24-icon
dock at DPR 2, six cycles of a 1.5 s scrub across about five icons and a release,
with and without the fix. Only the rebuild column differs:

| | without fix | with fix |
|---|---|---|
| rAF interval median / p99 / max | 16 / 18 / 19 ms | 16 / 18 / 18 ms |
| WebProcess CPU for the run | 3.44 s | 3.44 s |
| Layer rebuilds per scrub / per zoom end | 0 / 24 | about 10 / 26 |

One rebuild (display toggle plus forced layout) costs 0.03 ms on that dock,
averaged over 200 repetitions to beat WebKit's 1 ms timer. The fix adds about
12 per zoom cycle, about 0.4 ms spread over many frames. Limits: the virtual
output runs at 60 Hz, not the user's 120 Hz; intervals are page rAF timing,
not KWin presentation timing; the small texture re-upload per rebuild happens
in the compositor and is only visible through frame pacing. If a future
WebKitGTK moves the 128x128 line, the risk is the flash returning, not a
slowdown; `page2.html` rechecks the line.

Live verification (2026-09-25): the user confirmed the flash is gone and icon
fidelity matches what they always had.

## Portability / caveats

- The mm-shim reads the connected connector's EDID at runtime; the card number and
  connector name are not hardcoded. On a machine where GDK and DRM already agree, it
  no-ops.
- The `-rdynamic` export and the interposed symbol names are load-bearing; renaming
  or dropping either silently reverts to the 60Hz timer.
- The dev profiler (`__magProfile`, `bridgeMuted`) is intentionally left in for
  now; strip it behind a build-time flag before shipping.
