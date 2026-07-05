# High-refresh (120Hz) rendering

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
- `build.rs` adds `-rdynamic` (scoped to the `svelte-dock` bin) so those symbols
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

## Result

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

## Portability / caveats

- The mm-shim reads the connected connector's EDID at runtime; the card number and
  connector name are not hardcoded. On a machine where GDK and DRM already agree, it
  no-ops.
- The `-rdynamic` export and the interposed symbol names are load-bearing; renaming
  or dropping either silently reverts to the 60Hz timer.
- The dev profiler (`__magProfile`, `bridgeMuted`) is intentionally left in for
  now; strip it behind a build-time flag before shipping.
