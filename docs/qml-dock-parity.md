# Dock surface port: parity checklist

Recorded 2026-10-31 against the working tree at `4900e7e`
(`frontend/src/App.svelte`, 5,581 lines). The WebKit dock was deleted in
package release 85 (QML dock port, slice 6): read the file and line
references here at that commit, e.g. `git show 4900e7e:frontend/src/App.svelte`. This is the list the QML dock in
[qml-dock-port.md](qml-dock-port.md) is built and verified against. Every row
states what the WebKit dock does today, literally. The Parity note column says
what a port must watch; empty means "port as written".

Scope: the dock surface only (`App.svelte` + `frontend/src/lib/*.js` it
imports, plus `frontend/src/app.css`). Settings, the host and the native
helpers (plate, tooltip, menu, thumbnailer, stacks, dialog) are out of scope;
their inputs are listed in section 22.

## 0. Conventions

- Refs are `path:line` from the repo root.
- px means CSS / logical px. "device px" means px × `deviceScale`. On the user's
  1.5 output WebKitGTK reports `devicePixelRatio` 2 (`deviceScale`), the host
  pushes `outputScale` 1.5, and GTK composites the page × 0.75 (section 19).
- CSS keyword easings, as WebKit defines them:
  `ease` = `cubic-bezier(0.25, 0.1, 0.25, 1)`,
  `ease-in` = `cubic-bezier(0.42, 0, 1, 1)`,
  `ease-out` = `cubic-bezier(0, 0, 0.58, 1)`, `linear`.
- CSS blur semantics: `blur(r)` is a Gaussian with σ = r. `drop-shadow()` and
  `box-shadow` blur `b` is σ = b / 2; `box-shadow` spread grows the shape first.
- CSS keyframe semantics a keyframe evaluator must follow:
  1. An element-level `animation-timing-function` applies to EACH keyframe
     interval, not to the whole animation.
  2. A keyframe's own `animation-timing-function` governs the interval that
     starts at that keyframe.
  3. A property interpolates only between keyframes that list it (sparse
     keyframes; `icon-enter` relies on this).
  4. `both` / `forwards` hold the end value until the animation is removed.
  5. Class removal removes the animation at once (no reverse).
- Worked numbers use App.svelte's initial state (layout
  `frontend/src/App.svelte:198`, surface `frontend/src/App.svelte:128`,
  behaviour `frontend/src/App.svelte:211`), floating mode, 1.5 output. The host
  pushes the live values; parity is against the formulas.

## 1. Config inputs and derived geometry

### 1a. `dockGeometry()` (`frontend/src/lib/dock-geometry.js:10`)

All metrics are `Math.round`ed then clamped.

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `base` (BASE) | `layout.icon_size`, round, clamp 24..96 (default 50) | `frontend/src/lib/dock-geometry.js:14` | Auto-fit may lower it (1c) |
| `maxZoom` | `layout.max_zoom`, clamp 1..2.5, not rounded (default 1.8) | `frontend/src/lib/dock-geometry.js:15` | |
| `zoomBump` (BUMP) | `maxZoom - 1` | `frontend/src/lib/dock-geometry.js:31` | |
| `separatorWidth` (SEP_W) | 14, min 1; App never passes it | `frontend/src/lib/dock-geometry.js:32` | Always 14 |
| `tileGap` (GAP) | `layout.tile_gap`, clamp 0..48 (default 20) | `frontend/src/lib/dock-geometry.js:33` | |
| `padX` (PADX) | `layout.side_padding`, clamp 0..64 (default 16) | `frontend/src/lib/dock-geometry.js:34` | |
| `padTop` | `layout.top_padding`, clamp 0..64 (default 16) | `frontend/src/lib/dock-geometry.js:17` | |
| `padBottom` (PAD_BOTTOM) | `layout.bottom_padding`, clamp 4..64 (default 16) | `frontend/src/lib/dock-geometry.js:18` | |
| `indicatorSize` | `layout.indicator_size`, clamp 2..min(12, padBottom) (default 6) | `frontend/src/lib/dock-geometry.js:20` | |
| `indicatorBottomOffset` | `layout.indicator_offset`, clamp 0..max(0, padBottom − indicatorSize) (default 6) | `frontend/src/lib/dock-geometry.js:21` | |
| `indicatorBottom` | `indicatorBottomOffset − padBottom` (−10 at defaults) | `frontend/src/lib/dock-geometry.js:47` | CSS `bottom` of the dot relative to the BASE box |
| `marginBottom` (MARGIN_BOTTOM) | `layout.floating_margin`, clamp 0..48 (default 8) | `frontend/src/lib/dock-geometry.js:37` | |
| `reservedTopClearance` | clamp 0..48 (default 0) | `frontend/src/lib/dock-geometry.js:38` | |
| `falloffRadius` (RADIUS) | `layout.falloff_radius`, clamp 40..400 (default 120) | `frontend/src/lib/dock-geometry.js:42` | |
| `tooltipGap` | 6 (App never passes it) | `frontend/src/lib/dock-geometry.js:43` | |
| `plateHeight` (PLATE_H) | `base + padTop + padBottom` (82) | `frontend/src/lib/dock-geometry.js:48` | |

### 1b. Values App.svelte derives

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `bottomFill` | docked ? 0 : MARGIN_BOTTOM (8) | `frontend/src/App.svelte:885` | Every gap-keyed geometry reads it |
| `FACE_MAX` | `BASE * (1 + BUMP)` (90) | `frontend/src/App.svelte:907` | |
| `ENVELOPE_H` | `PLATE_H + ceil(BUMP * BASE)` (122) | `frontend/src/App.svelte:857` | Menu anchor height |
| `INPUT_REST_H` | `PLATE_H + bottomFill` (90) | `frontend/src/App.svelte:886` | |
| `HOVER_TOP_GAP` | 3 | `frontend/src/App.svelte:891` | |
| `INPUT_HOVER_H` | `max(INPUT_REST_H, bottomFill + PAD_BOTTOM + ceil(BASE*(1+BUMP)) + 3)` (117) | `frontend/src/App.svelte:897` | Hover keep-zone height |
| `TOOLTIP_H` | `20 + 2 * tooltip.padding_y` (32) | `frontend/src/App.svelte:971` | Constant; the measured body is 18 + 2·pad_y (open question 15) |
| `TOOLTIP_BOTTOM` | `PAD_BOTTOM + BASE*(1+BUMP) + tooltipGap` (112) | `frontend/src/App.svelte:976` | |
| `TOOLTIP_ANCHOR_BOTTOM` | `round(TOOLTIP_BOTTOM + bottomFill)` (120) | `frontend/src/App.svelte:980` | Shared by tooltip, popup, stack |
| `ANCHOR_H` | 256; must equal `ANCHOR_H` in `wl.rs` | `frontend/src/App.svelte:925` | |
| `MENU_HEADROOM` | 0 | `frontend/src/App.svelte:936` | |
| `HIDDEN_BOUNCE_CLEARANCE` | `hiddenLaunchBounceClearance(BASE, FACE_MAX)` (78) | `frontend/src/App.svelte:911` | Formula in section 10 |
| Rest row | `restRow(tiles)`: per-tile base width (icon BASE, separator SEP_W, drop placeholder BASE); `total = Σbw + (n−1)·GAP`; centres from `−total/2` (row coords, 0 = row centre) | `frontend/src/App.svelte:864` | One formula for magnify, reorder, drop, plate, mingeom, menus |
| `restingPlateW` | `restRow(renderTiles).total + 2*PADX` | `frontend/src/App.svelte:3117` | Includes drop placeholder and exiting tiles |
| `rowCx` | `Math.round((innerWidth − restingPlateW) / 2)` | `frontend/src/App.svelte:3132` | Row placement is rounded; magnify math uses exact `innerWidth/2` (open question 16) |
| `viewportW` | `window.innerWidth` (icon window = full screen width) | `frontend/src/App.svelte:831` | |

### 1c. Auto-fit

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Switch | `layout.auto_fit_icons === false` disables | `frontend/src/App.svelte:839` | |
| Rule | Largest integer size ≤ configured with `rest + base·bump·maxZoomMass(radius, base+gap, iconCount) + 2·padX ≤ innerWidth − 2·8`; floor 24 | `frontend/src/lib/dock-geometry.js:103` | |
| `maxZoomMass` | `min(iconCount, (4/3·radius) / ∫cell)`, ∫cell = kernel integral over ±pitch/2 | `frontend/src/lib/zoom-envelope.js:84` | |
| Counts | From `displayTiles` (includes exiting tiles, excludes drop placeholder) | `frontend/src/App.svelte:832` | A drag-over must not change the size |

### 1d. Worked defaults

| Value | Default |
|---|---|
| BASE / BUMP / FACE_MAX | 50 / 0.8 / 90 |
| PLATE_H / ENVELOPE_H | 82 / 122 |
| INPUT_REST_H / INPUT_HOVER_H | 90 / 117 |
| TOOLTIP_BOTTOM / anchor | 112 / 120 |
| Menu anchor bottom (`bottomFill + ENVELOPE_H + 8`) | 138 |
| mingeom y (`ANCHOR_H − bottomFill − PAD_BOTTOM − BASE`) | 182 |
| Icon window height (1e) | 235 |
| Exclusive zone | 82 |
| Visibility slide travel (`.dock` height + 12) | 86 |
| HIDDEN_BOUNCE_CLEARANCE | 78 |
| Bounce rise a (scale 1 / 1.8) | 27 / 37.8 |
| Rest raster (dpr 2) / FACE_MAX raster | 100 / 180 device px |
| Shadow as rendered at rest (section 3c) | ambient `0 3.6px 5.4px rgba(0,0,0,0.2)`, key `0 12.6px 18px rgba(0,0,0,0.46)` |

### 1e. Icon window size and zone (`layout` message)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Width | `round(screen.width)` (fallback 1920), fixed, never resized | `frontend/src/App.svelte:3141` | |
| `hoverHeadroomH` | `PLATE_H + ceil(BUMP*BASE) + TOOLTIP_H + tooltipGap + 8 + MENU_HEADROOM` | `frontend/src/App.svelte:3144` | |
| `dragSafeH` | `150 + PAD_BOTTOM + BASE/2 + BASE*1.25/2 + 4` | `frontend/src/App.svelte:3148` | |
| `bounceSafeH` | `PAD_BOTTOM + BASE + HIDDEN_BOUNCE_CLEARANCE` | `frontend/src/App.svelte:3153` | |
| Height | `ceil(max(hover, drag, bounce)) + bottomFill` | `frontend/src/App.svelte:3154` | Extends down to the screen edge |
| Zone | `max(0, ceil(PLATE_H) + bottomFill + topClearance − MARGIN_BOTTOM)` | `frontend/src/lib/dock-geometry.js:131` | |
| Send | `{type:'layout', w, h, zone, margin: MARGIN_BOTTOM}`, deduped on `w:h:zone:margin`; resets the input dedupe | `frontend/src/App.svelte:3166` | |

## 2. Element tree, transforms, z-order

```text
#app (flex, align-items:flex-end, justify-content:flex-start)
└ .dock  (full width, will-change:transform, slide transform inline)
  ├ .row  (z 1, translateX(--row-cx), flex, gap GAP, bottom-padded)
  │ └ .icon-slot ×n  (animate:flip; BASE or SEP_W wide, BASE tall)
  │   └ button.icon  (BASE box, translateX(--tx + --drag-shift))
  │     ├ .icon-face  (abs left 50% bottom 0, --icon-size², translateX(-50%))
  │     │ └ .icon-enter.startup-reveal-icon  (origin face centre)
  │     │   └ .launch-visibility-track  (inline translateY for hidden bounces)
  │     │     └ .icon-bounce  (bounce / flash animations, press brightness)
  │     │       ├ canvas.ico [.stack-base]   or   .fallback [.stack-base]
  │     │       ├ canvas.ico.stack-arrow      (folders only)
  │     │       └ .count-scale > .count       (windows > 1)
  │     └ ::after  (running/active dot)
  ├ .tooltip-track > .tooltip  (z 2, measuring only, never visible)
  └ .dbg ×2 (z 90, debug only)
.drag-follower  (sibling of .dock, position:fixed, z 60)
```

Source: `frontend/src/App.svelte:4722`–`frontend/src/App.svelte:4895`.
Separators render `button.icon.sep > .icon-enter > .sep-line` (no face, no
bounce). Before `startupRenderIcons`, a slot holds `.startup-slot` (opacity 0).

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Surface order | Plate (native helper) below the icon window; host re-raises the icon window after the plate maps (ZPR-25) | `frontend/src/App.svelte:1033` | |
| In-window z | `.row` 1 < `.tooltip-track` 2 < `.drag-follower` 60 < `.dbg` 90 | `frontend/src/App.svelte:4962` | |
| Tile paint order | `.fallback` (non-positioned, so below every positioned sibling) < `.ico` < `.ico.stack-arrow` < `.count-scale` < `.icon::after` dot | `frontend/src/App.svelte:4806` | |
| Between tiles | Later DOM order paints on top | `frontend/src/App.svelte:4741` | Matters during flip / drag shift overlap |
| Follower outside `.dock` | Permanent `will-change` makes `.dock` a containing block for fixed children | `frontend/src/App.svelte:4873` | Web-only reason; keep viewport coordinates |

## 3. Rest tile

### 3a. Layout

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Row | flex, `gap: GAP`, `align-items: flex-end`, `padding: 0 PADX (PAD_BOTTOM + bottomFill)`, `transform: translateX(rowCx)` | `frontend/src/App.svelte:4960` | Row left edge incl. padding sits at `rowCx` |
| Slot | `flex: 0 0 BASE`, BASE × BASE, content centred; separator `SEP_W` wide | `frontend/src/App.svelte:5029` | |
| Icon vertical | Bottom of the BASE box at `PAD_BOTTOM + bottomFill` above the window bottom (= screen edge) | `frontend/src/App.svelte:4971` | |
| `.icon` | BASE × BASE (separator SEP_W × BASE), padding 0, border none, background transparent, radius 12 (invisible), `cursor: default` | `frontend/src/App.svelte:5081` | No visible chrome |
| `.icon` transform | `translate3d(calc(var(--tx) + var(--drag-shift)), 0, 0)`, origin centre bottom | `frontend/src/App.svelte:5094` | |
| `.icon-face` | abs `left:50%; bottom:0`, `--icon-size` square, `translateX(-50%)`, origin centre bottom, `pointer-events:auto` | `frontend/src/App.svelte:5155` | Face is the hit target when magnified |
| `.icon-enter`, track, `.icon-bounce` | 100% of the face, flex centred, `pointer-events:none` | `frontend/src/App.svelte:5176` | |
| `.icon-enter` padding | `box-sizing: content-box; padding: 20px; margin: -20px; transform-origin: center` | `frontend/src/App.svelte:5194` | Origin = face centre; padding keeps `blur()` unclipped |
| `.ico` at rest | abs `left:50%; bottom:0`, box `--icon-size` (= BASE), `transform: translate3d(--snap-x, --snap-y, 0) translateX(-50%)`, no transition | `frontend/src/App.svelte:5285` | Exact-size raster on the device grid |
| `.fallback` | 100% of face, radius 12, `font: 600 20px system-ui`, white text, background `rgba(255,255,255,0.14)`, initial letter upper-cased (`(name.trim()[0] or '?')`) | `frontend/src/App.svelte:5331` | No shadow; font size does not scale with zoom, box does |
| Empty state | `"no windows"`, `rgba(255,255,255,0.4)`, 13px, padding 0 8px, only when `displayTiles` empty and startup done | `frontend/src/App.svelte:4856` | Plate is `2·PADX` then (open question 19) |
| `.startup-slot` | 100% × 100%, opacity 0 | `frontend/src/App.svelte:5067` | |
| Global | `html, body` transparent, `overflow:hidden`, `font-family: system-ui, sans-serif`, `color-scheme: dark` | `frontend/src/app.css:1` | Every text inherits `system-ui` |

### 3b. Per-tile CSS custom properties (`iconStyle`)

`frontend/src/App.svelte:3096`, written every render:

| Var | Exact value | Parity note |
|---|---|---|
| `--tx` | `view.tx[i].toFixed(2)` px | 2-decimal quantization |
| `--drag-shift` | `dragShiftFor(i, g).toFixed(2)` px | |
| `--icon-size` | `(BASE * scale).toFixed(2)` px | |
| `--bounce-rise` | `launchBounceRise(scale).toFixed(2)` px | |
| `--ico-scale` | `(scale / (1 + BUMP)).toFixed(4)` | |

Dock-level vars (`frontend/src/App.svelte:4730`): `--base`, `--face-max`,
`--gap`, `--pad-x`, `--pad-bottom`, `--indicator-size`, `--indicator-bottom`,
`--zoom-mul` = `(1+BUMP).toFixed(4)`, `--counter-badge-size`,
`--counter-badge-font-size`, `--counter-badge-background`,
`--counter-badge-text`, `--counter-badge-outline`,
`--counter-badge-asterisk-size` (`frontend/src/App.svelte:4732`),
`--tooltip-bottom`, `--tooltip-pad-x`, `--tooltip-pad-y`,
`--icon-shadow-filter`, `--ico-shadow-filter`,
`--drag-follower-lift-filter`, `--bottom-fill`, `--sep-w`,
`--visibility-edge-gap` (12px). `--visibility-duration` is set but unused;
`--stack-fade` is read but never set (falls back to 180ms).

### 3c. Icon shadow

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Config | `icon_shadow`: `enabled` true, `color` `#000000`, `key_offset_y` 7, `key_blur` 10, `key_opacity` 0.46, `ambient_offset_y` 2, `ambient_blur` 3, `ambient_opacity` 0.2 | `frontend/src/App.svelte:175` | |
| Colour helper | 6-digit hex → `rgba(r, g, b, opacity)`; anything else → black | `frontend/src/App.svelte:1785` | |
| Filter string | `drop-shadow(0 {ambient_offset_y·k}px {ambient_blur·k}px rgba(c, ambient_opacity)) drop-shadow(0 {key_offset_y·k}px {key_blur·k}px rgba(c, key_opacity))` — ambient first, key second | `frontend/src/App.svelte:1792` | Two stacked drop-shadows: the key shadow also shadows the ambient one |
| Dock icons | `--ico-shadow-filter` with `k = 1 + BUMP`; applied by `.icon .ico { filter }` in every state | `frontend/src/App.svelte:1802`, `frontend/src/App.svelte:5300` | Includes the folder's close arrow; never the fallback |
| Rendered lengths, rest path | Box is `--icon-size` with no scale, so on screen = config × (1+BUMP) (key 12.6 / 18 px at defaults) | `frontend/src/App.svelte:5285` | Read from CSS, not measured (open question 1) |
| Rendered lengths, magnify path | Box FACE_MAX scaled by `scale/(1+BUMP)`, so on screen = config × scale | `frontend/src/App.svelte:5261` | Jumps vs the rest path at the box swap (section 4f) |
| Disabled | `enabled:false` → `none` | `frontend/src/App.svelte:1798` | |
| Follower image | `--icon-shadow-filter` with k = 1 on the `<img>` | `frontend/src/App.svelte:5152` | |
| Follower lift | `drop-shadow(0 10px 18px rgba(0, 0, 0, 0.5))` on the follower box ONLY when icon shadows are disabled, else `none` | `frontend/src/App.svelte:1805` | |

## 4. Magnification

### 4a. Constants

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Hover intent | `behavior.hover_delay_ms` (default 0), `setTimeout` before `hoverActive` | `frontend/src/App.svelte:937`, `frontend/src/App.svelte:2319` | 0 still defers one task |
| `ZOOM_IN_MS` / `ZOOM_OUT_MS` | 200 / 200 | `frontend/src/App.svelte:944` | |
| Curves | in `quad`, out `quad`: `easeOutQuad(t) = 1 − (1 − t)²`; dev alternatives `smooth` = `t²(3 − 2t)`, `linear` | `frontend/src/App.svelte:2027` | |
| `CURSOR_SMOOTH_MS` | 62 (per-icon shape chase) | `frontend/src/App.svelte:950` | |
| `PLATE_LEAD_MS` | 16 | `frontend/src/App.svelte:953` | Also used by the slide |
| Watchdog | `ZOOM_OUT_MS + 250` = 450 ms | `frontend/src/App.svelte:2091` | |

### 4b. Envelope (zoomAmount)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| State | `zoomAmount`, `zoomTarget` ∈ {0, 1}, `zoomFrom`, `zoomStart` | `frontend/src/App.svelte:2021` | |
| `zoomAmountAt(at)` | `t = clamp((at − zoomStart)/duration, 0, 1)`; duration = IN if `zoomTarget > zoomFrom` else OUT; `zoomFrom + (zoomTarget − zoomFrom)·ease(t)`; duration ≤ 0 → target | `frontend/src/App.svelte:2061` | Wall-clock, not per-frame steps |
| Retarget | `zoomFrom = zoomAmount`; reversal mid-ramp continues from there | `frontend/src/App.svelte:2039` | Leave-then-return is continuous |
| Open from rest | target 1 at amount 0 → `seedCursor(cursorX)` (clears shape history) and `zoomStart = 0` | `frontend/src/App.svelte:2045` | |
| First frame | `zoomStart === 0` → stamp `now`, return without advancing: the first presented frame is rest | `frontend/src/App.svelte:2072` | One-frame guard against a jump to peak after a stall |
| Watchdog | Armed on target 0; fires `resetZoomState` if still not at rest and pointer outside | `frontend/src/App.svelte:2090` | Frames can stop while unmapped; timers do not |

### 4c. Per-icon shape and scale

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Kernel | `f(d) = 1 − d²` for `|d| < 1`, else 0 | `frontend/src/lib/zoom-envelope.js:31` | |
| Cell average | `cellZoomFalloff(dist, R, cell) = ∫_{d−h}^{d+h} f(u/R) du / ∫_{−h}^{h} f(u/R) du`, `h = cell/2`; antiderivative `t − t³/3` | `frontend/src/lib/zoom-envelope.js:50` | Import verbatim |
| Target shape | `cellZoomFalloff(cursorX − (innerWidth/2 + restCenter_i), RADIUS, BASE + GAP)`; separators 0 | `frontend/src/App.svelte:2524` | Exact screen centre, raw cursor |
| Smoothing | `α = 1 − exp(−dt/62)`, `dt = min(64, now − lastShapeAt)` ms; first sample or tile-count change copies the target; a value within 0.001 of target lands on it | `frontend/src/App.svelte:1988` | On the shape only, never on the cursor or envelope |
| Scale | `s_i = 1 + BUMP · zoomAmount · renderShape_i` | `frontend/src/App.svelte:2455` | |
| Widths | `w_i = bw_i · s_i` (separators stay SEP_W) | `frontend/src/App.svelte:2456` | |
| Spread | `total = Σw + (n−1)·GAP`; centre_i = `−total/2 + Σ_{j<i}(w_j + GAP) + w_i/2`; `tx_i = centre_i − restCenter_i` | `frontend/src/App.svelte:3080` | Row grows symmetrically about its centre; gaps rigid |
| Nearest icon | Raw `cursorX` vs visual centre `innerWidth/2 + x + w_i/2`; separators skipped; strict `<` keeps the first on ties | `frontend/src/App.svelte:2486` | Drives tooltip and popup target |

### 4d. Frame loop (`recompute`, rAF)

| Step | Exact behaviour | Source |
|---|---|---|
| Start | `scheduleRecompute()` from a move, retarget, hover intent, tile change mid-hover; one rAF slot | `frontend/src/App.svelte:2329` |
| Before startup done | `suppressStartupHover()`: no zoom, no tooltip | `frontend/src/App.svelte:2414` |
| Drag / fall / commit / drop / drop settle | tooltip off, `scales = []`, ramp cancelled, stop | `frontend/src/App.svelte:2418` |
| Per frame | `advanceZoom` → `applyHoverForTiles`: shapes, scales, tooltip target, popup hover, `thumbanchor`, `menuanchor`, `stackanchor`, `plate`, `input` | `frontend/src/App.svelte:2424` |
| End at rest | amount = target = 0 and pointer outside → `resetZoomState()` | `frontend/src/App.svelte:2426` |
| Continue | envelope or shapes still moving → next rAF | `frontend/src/App.svelte:2428` |
| Settled at full zoom | schedule idle refine (retired, section 20) | `frontend/src/App.svelte:2431` |
| No tiles | plate `2·PADX`, input `2·PADX × INPUT_REST_H` | `frontend/src/App.svelte:2440` |

### 4e. Leave and teardown

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `resetZoom` (leave) | Clears hover intent, `hoverInside = false`, tooltip off, popup hover null; if `!hoverActive` or amount 0 or OUT ≤ 0 → immediate teardown, else target 0. `hoverActive` stays true during the ease-out | `frontend/src/App.svelte:2578` | Re-entry reverses the ramp |
| `stopZoomActivity` | Stops intent timer, rAF, tooltip, popup hover; keeps the pose | `frontend/src/App.svelte:2341` | |
| `resetZoomState` | `stopZoomActivity` + `scales = []` + ramp cancel + plate resting + drag-aware input | `frontend/src/App.svelte:2355` | |
| Tooltip during ease-out | Stays hidden (`!hoverInside`) even though the hover math runs | `frontend/src/App.svelte:2533` | |
| Menu close | Does not reset zoom | `frontend/src/App.svelte:3374` | |

### 4f. Raster box swap and transitions during magnification

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `magnifying` | Derived: `scales.length > 0`; class `.dock.magnifying` | `frontend/src/App.svelte:1828` | |
| Transitions off | `.dock.magnifying .icon, .ico, .icon-face { transition: none }` | `frontend/src/App.svelte:5112` | A CSS transition over per-frame writes is a ~62 ms first-order lag |
| Magnify box | `.ico` box FACE_MAX, `transform: translate3d(--snap-x, --snap-y, 0) translateX(-50%) scale(--ico-scale)`, origin centre bottom | `frontend/src/App.svelte:5249` | Rendered size = BASE·scale |
| Resting-raster hysteresis | Per icon: `growth = BASE·(scale − 1)·deviceScale`; resting while `growth ≤ (wasResting ? 1 : 0.5)` device px; class `.resting-raster` keeps the rest box while the dock magnifies | `frontend/src/lib/icon-raster.js:23`, `frontend/src/App.svelte:1523` | Box mechanism is web-only, but the shadow change at the swap is visible (3c) |
| Abrupt reset (drag start, drop, hide-reset) | `scales = []` in one frame: icon size snaps (rest `.ico` has no transition); `--tx` eases 110 ms `ease-out` on `.icon`; face box width/height ease 110 ms `ease-out` (fallback tile, hit area); the rest plate goes out with `snap: false`, so the host eases it | `frontend/src/App.svelte:5100`, `frontend/src/App.svelte:5171`, `frontend/src/App.svelte:5293` | Keep: size instant, position eased |
| Rest return without pulse | Rest `.ico` declares no transition so the box swap does not animate (measured 33 → 60 px pulse otherwise) | `frontend/src/App.svelte:5293` | |

## 5. Surface streams (plate, input, tooltip, anchors)

### 5a. Plate

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Message | `{type:'plate', w: max(1, round(w)), h: max(1, round(PLATE_H)), snap}` | `frontend/src/App.svelte:2368` | |
| Dedupe | Skips when rounded `w` and `h` both unchanged (snap not in the key) | `frontend/src/App.svelte:2371` | |
| `snap` default | `magnifying`: per-frame values snap; step changes (rest width, pin landing) let the host ease | `frontend/src/App.svelte:2368`, `src/bridge.rs:290` | |
| Hover width | `max(rest + BASE·BUMP·plateAmount·Σshape + 2·PADX, total + 2·PADX)` | `frontend/src/App.svelte:2480` | |
| Lead | `plateAmount = (zoomAmount === 0 && zoomTarget === 1) ? 0 : max(zoomAmount, zoomAmountAt(now + 16))` | `frontend/src/App.svelte:2476` | Lead only while expanding; first post-enter frame has none |
| Rest width | `restingPlateW`, from the layout effect when not hovering | `frontend/src/App.svelte:3119` | While hovering it reschedules recompute instead |
| Startup gate | Rest sends only after `startupDone` or `startupPlateShown` | `frontend/src/App.svelte:3125` | |
| Height | Constant PLATE_H; the plate never grows vertically | `frontend/src/App.svelte:2370` | |

### 5b. Input region

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Message | `{type:'input', w: max(1, ceil(w)), h: max(1, round(h))}`, deduped on `w:h` | `frontend/src/App.svelte:2378` | Ceil: never inside the visible pill |
| Rest | `restingPlateW × INPUT_REST_H` | `frontend/src/App.svelte:3995` | |
| Hover | `ceil(total + 2·PADX) × INPUT_HOVER_H` (icon envelope, not the plate lead) | `frontend/src/App.svelte:2514` | This rect is the host's hover keep-zone |
| Drag lease | Full window `winW × winH` from drag start through the landing / fall spring | `frontend/src/App.svelte:3993` | Shrinking mid-landing caused a compositor leave and auto-hide |
| Dedupe resets | `lastInputKey = ''` on layout change, dock mode change, drag start / end | `frontend/src/App.svelte:3170` | |

### 5c. Tooltip (native helper; the DOM element only measures)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| DOM tooltip | Always `opacity: 0; visibility: hidden` (`.visible` also sets opacity 0) | `frontend/src/App.svelte:5018`, `frontend/src/App.svelte:5026` | Port measures text instead |
| Measured font | `system-ui`, 14px, weight 660, `font-variation-settings: 'opsz' 19`, `letter-spacing: -0.2px`, `line-height: 18px`, `white-space: nowrap` | `frontend/src/App.svelte:5009` | Open questions 2, 3 |
| Box | `width: max-content; max-width: 340px; box-sizing: border-box; padding: tooltip.padding_y tooltip.padding_x` (6 / 15) | `frontend/src/App.svelte:5001` | |
| `w` | `min(340, max(1, ceil(offsetWidth + 4)))` (`TOOLTIP_MAX_W` 340, `TOOLTIP_WIDTH_FUDGE` 4) | `frontend/src/App.svelte:2817` | `offsetWidth` is an integer |
| `h` | `max(1, ceil(offsetHeight))` = 18 + 2·pad_y (30) | `frontend/src/App.svelte:2818` | |
| `cx` | `round(tooltipX − restingPlateW/2) + ttNudge`; `tooltipX = visualCentre − (innerWidth/2 − (rest + 2·PADX)/2)`; `TOOLTIP_CX_NUDGE` 0 | `frontend/src/App.svelte:2816` | |
| `bottom` | `TOOLTIP_ANCHOR_BOTTOM` | `frontend/src/App.svelte:2819` | |
| Visible when | startup done, `hoverInside`, nearest index valid, name non-empty, no thumbnail popup | `frontend/src/App.svelte:2536` | |
| Hidden when obstructed | `tooltipOverlapsSpan(cx, w, stackZone)` or `tooltipObstructed(cx, w, menuZone)`, gap 8 px: `cx + w/2 + 8 > left && cx − w/2 − 8 < right` | `frontend/src/lib/tooltip-zones.js:11` | |
| Menu open | `menuZone = [WHOLE_BAND]` (±∞) until the helper's first report | `frontend/src/App.svelte:3319` | |
| Visible message | `{type:'tooltip', visible:true, cx, w, h, bottom, name}`, deduped on `1:cx:w:h:bottom:name` | `frontend/src/App.svelte:2824` | |
| Hidden message | `{type:'tooltip', visible:false, cx:0, w:1, h:1, bottom:0, name:''}`, sent once (key `'0'`) | `frontend/src/App.svelte:2795` | |
| Cadence | Effect on visible/name/x/zones/padding → one rAF → `await tick()` → send | `frontend/src/App.svelte:2841` | At most one per frame, a frame behind the row |

### 5d. Anchors (live magnified centres)

`thumbVisualCenterOffsets` maps tile key → `visualCentre − innerWidth/2`, set
every hover frame (`frontend/src/App.svelte:2485`).

| Message | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `thumbanchor {offset_x}` | Popup open: `round(raw·4)/4`, deduped | `frontend/src/App.svelte:3485` | Quarter-px steps |
| `menuanchor {token, offset_x}` | Only with `menuSettings.arrows`, icon menus, not pending; quarter-px, deduped | `frontend/src/App.svelte:3516` | |
| `stackanchor {id, offset_x}` | Followed folder (set on open request and every `stackState`); quarter-px, deduped | `frontend/src/lib/stack-control.js:39`, `frontend/src/App.svelte:3498` | |
| `mingeom {rects}` | Per window `{uuid, x: round(innerWidth/2 + restCenter − BASE/2), y: ANCHOR_H − bottomFill − PAD_BOTTOM − BASE, w: BASE, h: BASE}`; deduped on JSON; skipped mid-drag | `frontend/src/App.svelte:2394` | Rest positions, never magnified |

## 6. Running / active / minimized indicator (`.icon::after`)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Shape | Circle (`border-radius: 50%`), `indicator_size` square | `frontend/src/App.svelte:5346` | |
| Position | `left: 50%`, `bottom: indicatorBottom` relative to the BASE box: bottom edge `bottomFill + indicator_offset` above the screen edge; centred on the `.icon` box | `frontend/src/App.svelte:5349` | Follows `--tx` and `--drag-shift`, never scales |
| Base (not running) | `opacity: 0`, `transform: translateX(-50%) scale(0.35)`, origin centre, background `rgba(255,255,255,0.45)` | `frontend/src/App.svelte:5354` | |
| Running | `opacity: 1`, `scale(1)` | `frontend/src/App.svelte:5364` | ≥ 1 window after the current-desktop filter |
| Active | background `rgba(255,255,255,1)`, `box-shadow: 0 0 16px 4px rgba(255,255,255,0.6)` | `frontend/src/App.svelte:5368` | Active = any window active |
| Minimized | Class set when all windows minimized; no CSS rule | `frontend/src/App.svelte:4777` | No visual difference from running |
| Transitions | `opacity 180ms ease, transform 220ms cubic-bezier(0.2, 0.9, 0.25, 1.35), background 220ms ease, box-shadow 220ms ease` | `frontend/src/App.svelte:5358` | Overshooting pop-in |
| Dragging / exiting | `opacity 0`, `scale(0.35)`, transitions `opacity 160ms ease-out, transform 180ms ease-out` | `frontend/src/App.svelte:5378` | |
| Before startup done | `opacity 0`, `transition: none`; at startup done it fades in 180 ms `ease` | `frontend/src/App.svelte:5374` | |
| Plus-lighter | Deliberately absent (WebKit cannot blend against the plate surface) | `frontend/src/App.svelte:5343` | Do not add a blend mode in QML either without a decision |

## 7. Counter badge

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Config | `counter_badge`: `enabled` true, `label` `'count'`, `size` 22, `font_size` 12, `asterisk_size` 12, `background_color` `#000000`, `text_color` `#ECECEC`, `outline_color` `#585858` | `frontend/src/App.svelte:185` | |
| Rendered when | `windows.length > 1` | `frontend/src/App.svelte:4829` | |
| Label | `enabled === false` or count ≤ 1 → null (wrapper `hidden`, display none); `'none'` → `''` (fill + outline, no text); `'asterisk'` → `'*'`; else `String(count)` | `frontend/src/lib/counter-badge.js:3` | |
| Wrapper rest | `.count-scale` abs `left:50%; bottom:0`, box `--icon-size`, `translate3d(--snap-x, --snap-y, 0) translateX(-50%)`, `--badge-mul: 1` | `frontend/src/App.svelte:5424` | Same snap as its icon |
| Wrapper magnify | box FACE_MAX, `scale(--ico-scale)`, origin centre bottom, `--badge-mul: --zoom-mul` | `frontend/src/App.svelte:5400` | Rendered = metric × scale, continuous with rest |
| Transition | None, deliberately | `frontend/src/App.svelte:5410` | A transition made it wobble and trail |
| Pill position | `top: −3px·mul; right: −3px·mul` from the face box corner | `frontend/src/App.svelte:5433` | |
| Pill size | `min-width` and `height` = `size·mul`; `padding: 0 (font_size·0.34·mul)`; `border-radius: 100px`; `box-sizing: border-box` | `frontend/src/App.svelte:5435` | |
| Border | `1px·mul solid outline_color` | `frontend/src/App.svelte:5442` | |
| Fill | `background_color` | `frontend/src/App.svelte:5443` | |
| Shadow | `0 1px·mul 3px·mul rgba(0,0,0,0.45), 0 0 1px·mul rgba(0,0,0,0.35)` | `frontend/src/App.svelte:5450` | |
| Text | `text_color`, `font-size: font_size·mul`, weight 600, `line-height: 1`, `font-variant-numeric: tabular-nums`, family `system-ui`; flex-centred | `frontend/src/App.svelte:5453` | Biggest text-raster risk (plan) |
| Optical lift | `.count-label { position: relative; top: −0.5px·mul }` | `frontend/src/App.svelte:5465` | The comment says 0.75 px; the value is −0.5 |
| Asterisk pill | `width = size·mul`, padding 0 (stays a circle) | `frontend/src/App.svelte:5471` | |
| Asterisk glyph | SVG 24×24 viewBox, `fill:none; stroke: currentColor; stroke-width: 3; linecap/linejoin round`; paths `M12 5v14`, `m18.065 8.496-12.125 7`, `m5.94 8.504 12.125 7`; drawn at `asterisk_size·mul` | `frontend/src/App.svelte:4835`, `frontend/src/App.svelte:5477` | Stroke scales with the box |
| Inherits | Bounce, flash, press brightness, enter / exit, startup springs (inside `.icon-bounce`); hidden with the face while dragging | `frontend/src/App.svelte:4829` | |

## 8. Separators (ZPR-26)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Slot / button | SEP_W (14) × BASE | `frontend/src/App.svelte:5039` | |
| Line | `width: 2px; height: BASE·0.8; border-radius: 2px; background: rgba(255,255,255,0.22)`, centred in the BASE box | `frontend/src/App.svelte:5048` | |
| Zoom | Shape 0 → scale 1; width stays SEP_W; splits nothing in the kernel (cell pitch stays BASE + GAP) | `frontend/src/App.svelte:2450` | |
| Interaction | No click, launch, tooltip or window binding; right-click → dock menu with "remove separator"; draggable (pinned) | `frontend/src/App.svelte:4756` | |
| Dragging | `.icon.sep.dragging .sep-line { opacity: 0 }`; follower shows a centred line | `frontend/src/App.svelte:5056` | |
| Startup | Gets the startup spring (`.icon-enter.startup-reveal-icon`) | `frontend/src/App.svelte:4764` | |

## 9. Folder pins and the stack close arrow

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Rasters | Folder icon `canvas.ico.stack-base` (or `.fallback.stack-base`) plus `canvas.ico.stack-arrow` from `frontend/src/assets/stack-close.svg`, both always mounted, same pipeline and shadow | `frontend/src/App.svelte:4810` | Arrow pre-warmed so the swap never waits |
| Arrow art | 256×256 SVG: superellipse body, fill gradient white .4 → .14 top-bottom, rim stroke 10 clipped inside (white .8 / .2 / .35 diagonal), chevron `M88.7 113.7 L128 151.1 L167.3 113.7` white .95, width 13.1, round caps | `frontend/src/assets/stack-close.svg:1` | |
| Toggle | `.icon.stack-close` when `stackPin === g.id` | `frontend/src/App.svelte:4779` | |
| Cross-fade in | Entering element: `opacity 1; visibility visible; transition: opacity var(--stack-fade, 180ms) ease-out, visibility 0s` | `frontend/src/App.svelte:5309` | Visibility on at once |
| Cross-fade out | Leaving element: `opacity 0; visibility hidden; transition: opacity 180ms ease-out, visibility 0s linear 180ms` | `frontend/src/App.svelte:5316` | Stops painting after the fade |
| Mid-zoom | The rule outranks the magnifying / rest `transition: none` rules | `frontend/src/App.svelte:5303` | A click usually lands mid-magnification |
| `stackState` | `{open, pin, zone}` → `stackPin = open ? pin : null`; `stackZone = open && zone[]` | `frontend/src/lib/stack-control.js:13`, `frontend/src/App.svelte:486` | |
| Arrow click | `takeClose`: clears the pin at once (arrow reverts), sends `closestack` | `frontend/src/lib/stack-control.js:23`, `frontend/src/App.svelte:3223` | A further click reopens (helper reverses) |
| Press capture | Press on a showing arrow: `preventDefault`, no drag; release closes even if the stack already dismissed | `frontend/src/lib/stack-control.js:17`, `frontend/src/App.svelte:4050` | |
| Open | `{type:'stack', id, offset_x: restCentre, bottom: TOOLTIP_ANCHOR_BOTTOM}`; dismisses the popup; anchor follows the live centre | `frontend/src/App.svelte:3228` | |
| Other routes | Escape while open → `closestack`; popup open → closes the stack first; middle-click → `openfolder` | `frontend/src/App.svelte:4409`, `frontend/src/App.svelte:3442`, `frontend/src/App.svelte:3285` | |
| Helper warmth | After startup: `{type:'stackhelper', warm}` when any pin is a folder, on change | `frontend/src/App.svelte:3507` | |

## 10. Launch bounces (a, c, m)

### 10a. Triggers and lifetime

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Variant | `behavior.launch_animation` ∈ `a` (default), `c`, `m`; class `.dock.b-{v}` | `frontend/src/App.svelte:1782` | |
| Start | `markLaunching(g)`: left-click on a non-running app; menu "New Window" when not running; a desktop action with launch feedback when not running | `frontend/src/App.svelte:2870` | Middle-click launches without a bounce |
| Timeout | `g.launch_timeout_ms` else `LAUNCH_TIMEOUT_MS` 15000; expiry removes the class immediately (no linger) | `frontend/src/App.svelte:2877` | Can stop mid-air (open question 17) |
| Window appeared | `clearLaunching(key, linger = true)` → `bounceLinger` keeps the class until the next `animationiteration` (rest pose) | `frontend/src/App.svelte:2890`, `frontend/src/App.svelte:4703` | Never snaps mid-air |
| Sibling satisfied | `launchSatisfiedByRunningSibling` → linger as above | `frontend/src/lib/task-groups.js:17`, `frontend/src/App.svelte:3048` | |
| Class | `.bouncing` while `(launching ∨ linger) ∧ ¬exiting ∧ dragKey ≠ key` | `frontend/src/App.svelte:4698` | |
| Element | `.icon-bounce`, `transform-origin: center bottom` while bouncing | `frontend/src/App.svelte:5210` | |
| Rise follows zoom | a: `--bounce-rise = 27·(1 + (max(1, scale) − 1)·0.5)`; c, m: fractions of `--icon-size` | `frontend/src/lib/dock-geometry.js:55` | Live per frame mid-bounce |
| Hidden dock | Bounce keeps running while hidden; its `.launch-visibility-track` gets `translate3d(0, clearance·(1 − slideProgress) px, 0)` (2 decimals, omitted ≤ 0.005) so it never peeks above the edge | `frontend/src/App.svelte:262`, `frontend/src/lib/dock-geometry.js:89` | Invisible while hidden, mid-cycle on reveal |
| Clearance | `ceil((max − rest) + max(30, launchBounceRise(max/rest), max·0.42, max·0.38))`, `max = BASE·(1 + BUMP·zoomAmount)` during a slide, FACE_MAX at rest | `frontend/src/lib/dock-geometry.js:71`, `frontend/src/App.svelte:329` | |

### 10b. Rules and keyframes (verbatim)

`frontend/src/App.svelte:5233`:

```css
  .dock.b-a .icon-bounce.bouncing {
    animation: launch-bounce-a 600ms linear infinite;
  }
  .dock.b-c .icon-bounce.bouncing {
    animation: launch-bounce-c 940ms cubic-bezier(0.3, 0, 0.3, 1) infinite;
  }
  .dock.b-m .icon-bounce.bouncing {
    animation: launch-bounce-m 1120ms linear infinite;
  }
```

`frontend/src/App.svelte:5530`:

```css
  /* A — Bounce: Smer Football's clean flight, with a slightly quicker apex turn. */
  @keyframes launch-bounce-a {
    0% {
      transform: translate3d(0, 0, 0);
      animation-timing-function: cubic-bezier(0, 0, 0.42, 1);
    }
    50.85% {
      transform: translate3d(0, calc(-1 * var(--bounce-rise, 27px)), 0);
      animation-timing-function: cubic-bezier(0.58, 0, 1, 1);
    }
    100% {
      transform: translate3d(0, 0, 0);
    }
  }
  /* C — squash & stretch: anticipate, launch stretched, land squashed */
  @keyframes launch-bounce-c {
    0% {
      transform: translate3d(0, 0, 0) scale(1, 1);
    }
    12% {
      transform: translate3d(0, 0, 0) scale(1.09, 0.9);
    }
    40% {
      transform: translate3d(0, calc(var(--icon-size, var(--base)) * -0.3), 0) scale(0.93, 1.12);
    }
    62% {
      transform: translate3d(0, 0, 0) scale(1.1, 0.88);
    }
    78% {
      transform: translate3d(0, 0, 0) scale(0.98, 1.03);
    }
    100% {
      transform: translate3d(0, 0, 0) scale(1, 1);
    }
  }
  /* M — recent macOS: one unwarped, deliberately slow ballistic hop. */
  @keyframes launch-bounce-m {
    0% {
      transform: translate3d(0, 0, 0);
      animation-timing-function: cubic-bezier(0.3, 0.68, 0.667, 1);
    }
    44% {
      transform: translate3d(0, calc(var(--icon-size, var(--base)) * -0.38), 0);
      animation-timing-function: cubic-bezier(0.333, 0, 0.667, 0.333);
    }
    86%,
    100% {
      transform: translate3d(0, 0, 0);
    }
  }
```

| Item | Exact value / definition | Parity note |
|---|---|---|
| a segments | 0 → 50.85%: `cubic-bezier(0, 0, 0.42, 1)`; 50.85% → 100%: `cubic-bezier(0.58, 0, 1, 1)` | Element easing `linear` is overridden per keyframe |
| c segments | All five intervals use `cubic-bezier(0.3, 0, 0.3, 1)`; scale is about centre bottom | Per-segment, not whole-animation |
| m segments | 0 → 44%: `cubic-bezier(0.3, 0.68, 0.667, 1)`; 44 → 86%: `cubic-bezier(0.333, 0, 0.667, 0.333)`; 86 → 100% hold | 14% rest dwell each cycle |
| Peaks at rest | a 27 px; c 0.3·BASE = 15 px; m 0.38·BASE = 19 px | |
| Flash conflict | `.dock.b-x .icon-bounce.bouncing` outranks `.icon-bounce.flashing`: a bouncing icon shows no pin flash | Open question 18 |

## 11. Icon enter and exit

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Enter trigger | A key new to `tiles` after `displayTilesReady && startupDone` → `entering: true`; cleared after `ENTER_MS` 460 | `frontend/src/App.svelte:3030`, `frontend/src/App.svelte:2968` | |
| Enter rule | `.icon.entering .icon-enter { animation: icon-enter 460ms linear both }` | `frontend/src/App.svelte:5204` | About the face centre |
| Exit trigger | A key gone from `tiles` stays at its old index with `exiting: true`; removed after `EXIT_MS` 300 (then neighbours flip) | `frontend/src/App.svelte:3035`, `frontend/src/App.svelte:2982` | Plate shrinks only at removal |
| Exit rule | `.icon.exiting .icon-enter { animation: icon-exit 300ms cubic-bezier(0.4, 0, 0.6, 1) both }`; `pointer-events: none` | `frontend/src/App.svelte:5207` | |
| Exit interrupts enter | `entering` forced false: the enter animation is dropped and exit starts from identity | `frontend/src/App.svelte:3040` | Possible jump if mid-enter |
| Return before removal | An exiting key that reappears is treated as new: exit timer cleared, enter restarts from 0% | `frontend/src/App.svelte:3026` | |
| Slot | Appears / leaves at full width at once; no width animation; neighbours flip, row slides (section 15f) | `frontend/src/App.svelte:4747` | |
| Late startup tiles | Keys absent from the startup reveal get `entering` when the dance ends | `frontend/src/App.svelte:1730` | |

`frontend/src/App.svelte:5491` (verbatim):

```css
  @keyframes icon-enter {
    0% {
      opacity: 0;
      filter: blur(10px);
      transform: translate3d(0, 22px, 0) scale(0.42);
    }
    22% {
      opacity: 1;
      filter: blur(2px);
      transform: translate3d(0, 6px, 0) scale(0.8);
    }
    46% {
      filter: blur(0);
      transform: translate3d(0, -3px, 0) scale(1.08);
    }
    68% {
      transform: translate3d(0, 1px, 0) scale(0.99);
    }
    84% {
      transform: translate3d(0, 0, 0) scale(1.004);
    }
    100% {
      opacity: 1;
      filter: blur(0);
      transform: translate3d(0, 0, 0) scale(1);
    }
  }
  @keyframes icon-exit {
    0% {
      opacity: 1;
      filter: blur(0);
      transform: translate3d(0, 0, 0) scale(1);
    }
    100% {
      opacity: 0;
      filter: blur(8px);
      transform: translate3d(0, 20px, 0) scale(0.3);
    }
  }
```

Sparse tracks in `icon-enter`: opacity 0% → 22% → 100%; filter 0% → 22% →
46% → 100%; transform at every keyframe. All `linear` within segments.
`blur()` σ equals the value (10 px at 0%). The blurred subtree is the whole
face: icon, arrow, badge, fallback.

## 12. Pin flash (already pinned)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Trigger | `dropResult(added, already)` and `pinResult(already)` → `flashPinned(appId)` per already-pinned id | `frontend/src/App.svelte:512`, `frontend/src/App.svelte:522` | |
| Targets | Pinned tiles with `app_id` or `folder_path` equal; spec-less matches preferred, else all candidates, else the id itself as key | `frontend/src/App.svelte:4433` | |
| Restart | Class off now, on in the next rAF, off after 460 ms (timer per key) | `frontend/src/App.svelte:4441` | Retriggers mid-flash |
| Rule | `.icon-bounce.flashing { animation: pin-flash 460ms cubic-bezier(0.3, 0, 0.2, 1) }`; no fill mode | `frontend/src/App.svelte:5215` | Easing applies per segment (three) |
| Origin | `.icon-bounce` default origin: face centre (not bottom) | `frontend/src/App.svelte:5176` | |

`frontend/src/App.svelte:5218` (verbatim):

```css
  @keyframes pin-flash {
    0% {
      transform: scale(1);
    }
    30% {
      transform: scale(1.28);
    }
    62% {
      transform: scale(0.94);
    }
    100% {
      transform: scale(1);
    }
  }
```

## 13. Press darkening

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Rule | `.icon.pressed .icon-bounce { filter: brightness(0.72) }`; no transition | `frontend/src/App.svelte:5328` | Instant on and off; covers icon, arrow, badge, fallback, not the dot |
| Set | Left press on a running, non-separator tile (icon or its edge-strip column) | `frontend/src/App.svelte:4057`, `frontend/src/App.svelte:3690` | Not on launch presses (they bounce) |
| Clear | Window `pointerup`, `pointerleave` / `pointercancel`, drag start | `frontend/src/App.svelte:4238`, `frontend/src/App.svelte:4389`, `frontend/src/App.svelte:4085` | |
| Separate wrapper | Not chained onto the shadow var: `none brightness()` is invalid CSS | `frontend/src/App.svelte:5323` | Web reason; keep the separate layer semantics |

## 14. Rest-position pixel snapping

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Goal | Each resting raster's left and bottom edges on whole device px | `frontend/src/App.svelte:1858` | Outcome kept; measuring mechanism is web-only |
| Delay | `REST_SNAP_DELAY_MS` 160 after the last trigger (outlasts the 110 ms ease) | `frontend/src/App.svelte:1873` | |
| Triggers | `magnifying` change, `displayTiles` change, `GEOMETRY` change, reveal repaint | `frontend/src/App.svelte:1932`, `frontend/src/App.svelte:1560` | |
| Skips | While magnifying (or raw mode); while a slide is in flight (re-arms); tiles inside `.bouncing` | `frontend/src/App.svelte:1883`, `frontend/src/App.svelte:1887`, `frontend/src/App.svelte:1897` | |
| Formula | `bx = (rect.left − snapX)·dpr`, `by = (rect.bottom − snapY)·dpr`; `snapX = (round(bx) − bx)/dpr`, same for y; written only if changed by ≥ 1e-3 | `frontend/src/App.svelte:1911` | Absolute, from un-snapped geometry: bounded to ½ device px forever |
| Carried through zoom | Both `.ico` transforms and the badge carry the same `--snap-x/y`, constant during the ramp | `frontend/src/App.svelte:5257`, `frontend/src/App.svelte:1922` | Dropping it in motion = a sub-pixel jump at the end of every ramp |
| Badge | Gets its icon's correction, not its own | `frontend/src/App.svelte:1918` | |

## 15. Drag reorder

### 15a. Constants

| Item | Exact value | Source |
|---|---|---|
| `DRAG_THRESHOLD` | 6 px (hypot from press) | `frontend/src/App.svelte:3946` |
| `DRAG_EDGE_SLACK` | 4 px | `frontend/src/App.svelte:3947` |
| `DRAG_SAFE_SIDE` | 120 px | `frontend/src/App.svelte:3948` |
| `DRAG_SAFE_UP` | 150 px (window height term only) | `frontend/src/App.svelte:3949` |
| `DRAG_FOLLOWER_SCALE` | 1.25 | `frontend/src/App.svelte:3950` |
| `DRAG_REST_SCALE` | 1 | `frontend/src/App.svelte:3951` |
| Abandon spring | ζ 0.45, ω 20 rad/s, 650 ms, 60 steps | `frontend/src/App.svelte:3953`, `frontend/src/App.svelte:4355` |
| Commit spring, moved | 680 ms, 82 steps, ζ 0.38, ω 18.5, stretch 0.14, skew 5.5°, intensity ≥ 0.45 | `frontend/src/App.svelte:4209` |
| Commit spring, same slot | 540 ms, 66 steps, ζ 0.46, ω 19, stretch 0.055, skew 1.5°, intensity ≥ 0.22 | `frontend/src/App.svelte:4209` |
| Slot deadzone | 6 px closer before retargeting | `frontend/src/App.svelte:4169` |

### 15b. Behaviour

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Eligible | Left press on a pinned tile (icons and separators); not on a showing stack arrow | `frontend/src/App.svelte:4058` | |
| No capture | Window-level move / up listeners; leaving the zone abandons | `frontend/src/App.svelte:3943` | Pointer capture acts as a grab here |
| Start | Popup dismissed, press dim cleared, row frozen (`scales = []`, ramp cancelled, tooltip off), plate rest, full-window input, `{type:'reorderdrag', on:true}` | `frontend/src/App.svelte:4083` | |
| Source tile | `.icon.dragging`: face opacity 0, `pointer-events: none`, dot fades (section 6), bounce stops | `frontend/src/App.svelte:5121` | |
| Follower | `position: fixed; left:0; top:0`, BASE × BASE (separator SEP_W), z 60, `will-change: transform`; `transform: translate3d(x, y, 0) translate(-50%, -50%) scale(s)`; `<img src=icon>` (or fallback / line), image shadow unscaled | `frontend/src/App.svelte:5127`, `frontend/src/App.svelte:4063` | `<img>` not canvas |
| Follower bounds | `x ∈ [halfW, innerWidth − halfW]`, `y ∈ [halfH, innerHeight − halfH]`, half sizes at the current scale | `frontend/src/App.svelte:4067` | |
| Move cadence | Pointer coalesced to one apply per rAF | `frontend/src/App.svelte:4141` | |
| Target slot | Nearest resting centre within pinned range `[0, min(pinnedCount, n) − 1]`; switch only if ≥ 6 px closer than the current | `frontend/src/App.svelte:4144` | |
| Neighbour shift | Tiles between home and target shift by `±(bw[home] + GAP)` via `--drag-shift`, eased by `.icon` `transform 110ms ease-out` | `frontend/src/App.svelte:4001` | Shift uses the dragged tile's own width |
| Abandon zone | `y < m` or `|x − innerWidth/2| > restingPlateW/2 + m + 120`, `m = BASE·1.25/2 + 4` | `frontend/src/App.svelte:4117` | |
| Abandon also on | Window `pointerleave` / `pointercancel`, Escape | `frontend/src/App.svelte:4391`, `frontend/src/App.svelte:4416` | |
| Release | Reorder `displayTiles` (clamped to pinned), `persistOrder` (optimistic local pins + `{type:'reorder', order}` by pin id), commit spring to the final slot centre `(innerWidth/2 + centre, innerHeight − PAD_BOTTOM − bottomFill − BASE/2)` | `frontend/src/App.svelte:4237` | |
| Release hover | `seedCursor(x)`, `hoverInside = true`, `hoverActive = false`: zoom resumes only after the next real move | `frontend/src/App.svelte:4273` | |
| Click swallow | `justDragged` eats the click after a drag | `frontend/src/App.svelte:4395` | |
| Handoff | `.row.handoff .icon { transition: none }` for two rAFs after release | `frontend/src/App.svelte:4029`, `frontend/src/App.svelte:4984` | Shift → reorder without a visible slide |
| End | `endCommit` / `endFall`: real icon reappears, input back to rest, `reorderdrag off`, `mingeom` resent (commit) | `frontend/src/App.svelte:4301`, `frontend/src/App.svelte:4371` | |
| New press during settle | Ends the commit / fall first | `frontend/src/App.svelte:4054` | |
| Lift shadow fade | `.drag-follower.falling { transition: filter 340ms ease-in; filter: none }` | `frontend/src/App.svelte:5141` | Only visible with icon shadows disabled |

### 15c. Spring (verbatim)

`frontend/src/App.svelte:4042`:

```js
  function dampedSpring(t, zeta, omega) {
    const wd = omega * Math.sqrt(1 - zeta * zeta);
    const env = Math.exp(-zeta * omega * t);
    return env * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t));
  }
```

`frontend/src/App.svelte:4187`:

```js
  function springFrames({ durationMs, steps, zeta, omega, frame }) {
    const frames = [];
    for (let i = 0; i <= steps; i++) {
      const p = i / steps;
      const t = p * (durationMs / 1000);
      frames.push({ offset: p, ...frame(dampedSpring(t, zeta, omega), p) });
    }
    return frames;
  }
```

### 15d. Commit animation (verbatim)

`frontend/src/App.svelte:4207`:

```js
  function commitFrames({ variant, startX, startY, endX, endY, startScale, dir }) {
    const moved = variant === 'moved';
    const durationMs = moved ? 680 : 540;
    const pull = Math.min(1, Math.hypot(startX - endX, startY - endY) / 110);
    const intensity = moved ? Math.max(0.45, pull) : Math.max(0.22, pull);
    const snapDir = dir || Math.sign(startX - endX) || 1;

    return {
      durationMs,
      frames: springFrames({
        durationMs,
        steps: moved ? 82 : 66,
        zeta: moved ? 0.38 : 0.46,
        omega: moved ? 18.5 : 19,
        frame(resp) {
          const x = endX + (startX - endX) * resp;
          const y = endY + (startY - endY) * resp;
          const baseScale = DRAG_REST_SCALE + (startScale - DRAG_REST_SCALE) * resp;
          const stretch = (moved ? 0.14 : 0.055) * intensity * resp;
          const scaleX = 1 + stretch;
          const scaleY = 1 - 0.72 * stretch;
          const skew = (moved ? 5.5 : 1.5) * snapDir * intensity * resp;
          return {
            transform: `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%) scale(${baseScale}) scaleX(${scaleX}) scaleY(${scaleY}) skewX(${skew}deg)`,
          };
        },
      }),
    };
  }
```

`frontend/src/App.svelte:4297`:

```js
    dragFallAnim = el.animate(frames, { duration: durationMs, easing: 'linear', fill: 'forwards' });
    dragFallAnim.onfinish = endCommit;
```

Variant: `moved` when the landed index differs from home. `dir`: moved →
`sign(landed − home)`; same slot → `sign(releaseX − slotX) || 1`
(`frontend/src/App.svelte:4260`). Start = last follower position and scale.

### 15e. Abandon fall (verbatim)

`frontend/src/App.svelte:4353`:

```js
    const zeta = DRAG_SPRING_ZETA;
    const omega = DRAG_SPRING_OMEGA;
    const durMs = 650;
    const steps = 60;
    const frames = [];
    for (let i = 0; i <= steps; i++) {
      const t = (i / steps) * (durMs / 1000);
      const resp = dampedSpring(t, zeta, omega);
      const x = homeX + (startX - homeX) * resp;
      const y = homeY + (startY - homeY) * resp;
      const s = DRAG_REST_SCALE + (startScale - DRAG_REST_SCALE) * resp;
      frames.push({ transform: `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%) scale(${s})` });
    }
    if (dragFallAnim) dragFallAnim.cancel();
    dragFallAnim = el.animate(frames, { duration: durMs, easing: 'linear', fill: 'forwards' });
    dragFallAnim.onfinish = endFall;
```

Home = `(innerWidth/2 + restCentre[home], innerHeight − PAD_BOTTOM −
bottomFill − BASE/2)`. Neighbours slide back with the 110 ms shift
transition (`dragTargetIndex = dragHomeIndex`). Keyframes have no offsets
(evenly spaced).

### 15f. Slot flip and row slide (structural moves)

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Flip | Svelte `animate:flip` on `.icon-slot`, `duration: startupDone && dragKey == null ? 180 : 0`; default easing `cubicOut` = `(t − 1)³ + 1` | `frontend/src/App.svelte:4747`, `frontend/node_modules/svelte/src/animate/index.js:13` | Fires only for kept items whose index changed |
| Flip sampling | Svelte 5 bakes `n = ceil(180 / 16.67) = 11` intervals (12 keyframes) of `translate(u·dx, u·dy) scale(1,1)`, eased at the sample points, played `linear` via `element.animate` | `frontend/node_modules/svelte/src/internal/client/dom/elements/transitions.js:431` | Piecewise-linear cubicOut (open question 7) |
| Flip delta | From / to rects measured before / after the DOM update, both including the row's in-flight transform | `frontend/node_modules/svelte/src/animate/index.js:31` | In-row shift only |
| Row slide | `.row.sliding { transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1) }` on `--row-cx` | `frontend/src/App.svelte:4981` | Runs alongside the flip |
| Arming | `slideReady` set 300 ms after `rowCx` stops changing; never before startup done (`.dock:not(.startup-done) .row { transition: none }`) | `frontend/src/App.svelte:1074`, `frontend/src/App.svelte:4977` | Startup snaps, later changes slide |

## 16. External file drop gap

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Enter | Window `dragenter`: depth +1, `dropActive`, popup dismissed, row frozen, gap opened | `frontend/src/App.svelte:4530` | |
| Gap index | Pinned resting centres left of the cursor: `count(innerWidth/2 + centre_i < clientX)` over pinned tiles, clamp `0..pinnedCount` | `frontend/src/App.svelte:4573` | |
| Placeholder | `{placeholder: true}` spliced into `renderTiles`; slot BASE wide; key `'__dropgap__'` | `frontend/src/App.svelte:4465` | Plate and row grow by BASE + GAP |
| Mark | Only while `dropActive`: fills the slot, `border-radius: 12px`, `border: 2px solid rgba(255,255,255,0.1)`, `background: rgba(255,255,255,0.06)` | `frontend/src/App.svelte:5073` | |
| Motion | Plate eases (host, snap false); row slides 220 ms; later tiles flip 180 ms | `frontend/src/App.svelte:3125` | |
| Over | Every `dragover` re-resolves the index; `dropEffect = 'copy'` | `frontend/src/App.svelte:4538` | |
| Leave | Depth −1; at 0 the gap closes | `frontend/src/App.svelte:4544` | |
| Drop | Mark off, slot held; hover seeded at drop x (`hoverActive = false`); `beginDropSettle` 400 ms fallback; URIs → `{type:'pindrop', uris, at: dropIndex(x)}` | `frontend/src/App.svelte:4591` | |
| Result | `dropResult(added, already)`: flash already-pinned; none added → close gap now; all added present → land | `frontend/src/App.svelte:512` | |
| Landing | Same update that brings the pins removes the placeholder; hover re-armed at the drop x and zoom eased back in | `frontend/src/App.svelte:3056`, `frontend/src/App.svelte:4503` | No close-then-reopen frame |
| URIs | Lines matching `^[a-z][a-z0-9+.-]*://` (not `#`), plus `file://[^"'\s<>)]+` from HTML | `frontend/src/App.svelte:4553` | Host substitutes the GDK file list (`src/drop_files.rs`) |

## 17. Visibility: auto-hide / dodge slide and reveal gate

### 17a. Slide constants

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Duration | `trunc(behavior.visibility.animation_ms)` (default 220) × `|target − from|` | `frontend/src/App.svelte:319`, `frontend/src/App.svelte:364` | Constant speed on reversal |
| Easing | JS `cubicBezierEase(0.4, 0, 0.2, 1)`: Newton on x, ≤ 5 iterations, stop at `|err| < 1e-5` or `|dx| < 1e-6`, clamp t | `frontend/src/App.svelte:293` | Port this JS verbatim; the plate receives its values |
| Travel | `.dock.offsetHeight + VISIBILITY_EDGE_GAP` = `BASE + PAD_BOTTOM + bottomFill + 12` (86), measured at ramp start | `frontend/src/App.svelte:336` | |
| Transform | `.dock` inline `translate3d(0, ((1 − p)·travel).toFixed(2) px, 0)`; `''` at p ≥ 1 | `frontend/src/App.svelte:327` | No transition on `.dock` |
| Hidden class | `.dock.visibility-hidden { pointer-events: none; transform: translate3d(0, calc(100% + 12px), 0) }` | `frontend/src/App.svelte:4926` | No opacity / visibility, by design |
| Bounce track | `clearance·(1 − p)` on bouncing tracks (section 10a) | `frontend/src/App.svelte:331` | |
| Stream | `{type:'slideprogress', generation, p, travel}`, `p = ease(elapsed + 16 ms)` clamped, deduped on p; travel excludes bounce clearance | `frontend/src/App.svelte:339`, `frontend/src/App.svelte:392` | |
| t0 | Claimed by the first rAF, not the schedule call | `frontend/src/App.svelte:352` | A stall delays the slide, never skips it |

### 17b. Hide

| Step | Exact behaviour | Source |
|---|---|---|
| `setVisibilityState(true, gen)` | Cancel pending reveal rAFs; clear reveal generation and startup pointer; dismiss popup | `frontend/src/App.svelte:636` |
| Land instantly when | `gen` 0, dock already hidden, or startup not done: zoom reset, `landSlide(false)`, `dockHidden = true`, `hidefinished` if gen | `frontend/src/App.svelte:641` |
| Streamed hide | Cancel refine; `resetZoom()` (ordinary ease-out, NOT a hard reset); `startSlideRamp(0, gen)` | `frontend/src/App.svelte:659` |
| Last ramp frame | Streams `0`; next rAF (generation and target checked): `dockHidden = true`, inline transform cleared, `{type:'hidefinished', generation}` | `frontend/src/App.svelte:418` |
| Post-hide normalize | If still zoomed: `resetZoomState()` after an 80 ms timer (timers run unmapped, rAF may not) | `frontend/src/App.svelte:437` |

### 17c. Reveal (gate)

| Step | Exact behaviour | Source |
|---|---|---|
| Resync, gen 0 | Only if hidden and no reveal in flight: land shown | `frontend/src/App.svelte:664` |
| Mid-hide reversal | Ramp running or dock on screen below 1 → `revealready` at once | `frontend/src/App.svelte:674` |
| Prepare | `landSlide(false)`, `dockHidden = true`, two rAFs, then `{type:'revealready', generation}` if still current | `frontend/src/App.svelte:684` |
| `startVisibilityReveal(gen, x?, y?)` | Returns false on a generation mismatch. If hidden: replace the hidden class with the identical inline start pose in one flush; repaint canvases; `startSlideRamp(1, gen)`; with a pointer, seed hover so zoom ramps during the slide | `frontend/src/App.svelte:694` |
| Last ramp frame | Next rAF (checked): stream `1`, clear reveal generation, `{type:'revealfinished', generation}` | `frontend/src/App.svelte:403` |
| Retarget | Every ramp cancels and reschedules its rAF (a stale finish callback must not swallow a new ramp) | `frontend/src/App.svelte:367` |

## 18. Startup reveal

### 18a. Sequence

| Step | Exact behaviour | Source | Parity note |
|---|---|---|---|
| 1 | `ready` on mount | `frontend/src/App.svelte:777` | |
| 2 | Wait for `displayTilesReady && slideReady` (row centre stable 300 ms) | `frontend/src/App.svelte:3186` | |
| 3 | No tiles: `startupDone`, `startupdone`, `startuprevealdone` | `frontend/src/App.svelte:3191` | |
| 4 | Mount tiles invisibly (`startupMounted`), then one rAF → `{type:'startupdone'}` | `frontend/src/App.svelte:3200`, `frontend/src/App.svelte:1014` | Mount cost paid before the host reveals |
| 5 | Dock hidden (dodge / auto-hide cold start): send resting plate + input, warm decodes, wait for the reveal | `frontend/src/App.svelte:3208` | Dance plays on screen after the slide |
| 6 | Decode icons, race `STARTUP_DECODE_TIMEOUT_MS` 90 | `frontend/src/App.svelte:1602` | |
| 7 | `showStartupPlate`: plate `restingPlateW` (snap false), input rest | `frontend/src/App.svelte:1672` | |
| 8 | Wait `STARTUP_PLATE_LEAD_MS` 55 AND `setIconsStacked` (or `STARTUP_STACK_TIMEOUT_MS` 2000) | `frontend/src/App.svelte:1688` | Icons never visible before the re-raise |
| 9 | Two rAFs; abort if hidden or already revealed | `frontend/src/App.svelte:1696` | |
| 10 | Freeze `startupRevealKeys`; `{type:'startuprevealstarted'}`; render that subset; start springs | `frontend/src/App.svelte:1708` | |
| 11 | After `760 + min(n − 1, 100)·22 + 90` ms: late tiles enter, `startupDone`, `{type:'startuprevealdone'}`, replay a pending pointer, cancel springs one rAF later | `frontend/src/App.svelte:1724` | 1312 ms for 22 icons |

### 18b. States before `startup-done`

| Item | Exact value / definition | Source |
|---|---|---|
| Icon pose | `.dock:not(.startup-done) .icon-enter { opacity: 0; transform: translate3d(0, 14px, 0) scale(0.82) }` (covered by spring frame 0 once springs run) | `frontend/src/App.svelte:5200` |
| Row | `pointer-events: none; transition: none` | `frontend/src/App.svelte:4977` |
| Dots | `opacity: 0; transition: none` | `frontend/src/App.svelte:5374` |
| Hover | Suppressed; a host pointer seed is stored and replayed after the dance | `frontend/src/App.svelte:2280`, `frontend/src/App.svelte:1025` |
| Rendered tiles | Only `startupRevealKeys` during the reveal (`visualTiles`) | `frontend/src/App.svelte:4457` |

### 18c. Spring (verbatim)

`frontend/src/App.svelte:1633`:

```js
  function startupIconFrames() {
    return springFrames({
      durationMs: STARTUP_ICON_MS,
      steps: 76,
      zeta: 0.43,
      omega: 18.5,
      frame(resp, p) {
        const y = 18 * resp;
        const baseScale = 1 + (0.9 - 1) * resp;
        // Same-slot reorder uses a small spring-driven squash/stretch. Keep that
        // language here, just without x/y travel or skew.
        const stretch = 0.035 * resp;
        const scaleX = 1 + stretch;
        const scaleY = 1 - 0.72 * stretch;
        return {
          opacity: p < 0.18 ? p / 0.18 : 1,
          transform: `translate3d(0, ${y.toFixed(3)}px, 0) scale(${baseScale.toFixed(4)}) scaleX(${scaleX.toFixed(4)}) scaleY(${scaleY.toFixed(4)})`,
        };
      },
    });
  }

  function runStartupIconSprings() {
    if (!dockEl) return;
    for (const anim of startupIconAnims) anim.cancel();
    startupIconAnims = [];
    const frames = startupIconFrames();
    const els = dockEl.querySelectorAll('.startup-reveal-icon');
    els.forEach((el, i) => {
      const anim = el.animate(frames, {
        duration: STARTUP_ICON_MS,
        delay: Math.min(i, STARTUP_STAGGER_CAP) * STARTUP_STAGGER_MS,
        easing: 'linear',
        fill: 'both',
      });
      startupIconAnims.push(anim);
    });
  }
```

`STARTUP_ICON_MS` 760, `STARTUP_STAGGER_MS` 22, `STARTUP_STAGGER_CAP` 100
(`frontend/src/App.svelte:984`). Target: `.icon-enter` of every icon and
separator, in DOM order (stagger index includes separators). Origin: face
centre. `fill: both` holds frame 0 (opacity 0, y 18 px, scale 0.9) through
the delay. Final frame has a residual ≈ 0.0024 of the spring (y ≈ 0.04 px)
until cancelled.

## 19. DPR and fractional scale

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| `deviceScale` | `window.devicePixelRatio` (WebKitGTK integer ceiling: 2 on 1.5), re-read on a `(resolution: Ndppx)` media change | `frontend/src/App.svelte:1130` | Qt gives the true 1.5 per window |
| `outputScale` | Host push `setOutputScale(s)`, null if absent | `frontend/src/App.svelte:549` | |
| `rasterScale` | `outputScale ? min(deviceScale, outputScale) : deviceScale` | `frontend/src/App.svelte:1144` | |
| `mipFootprint` | `max(1, deviceScale / rasterScale)` = 4/3 on 1.5 | `frontend/src/App.svelte:1150` | Band-limits mips for the ×0.75 composite |
| Page composite | WebKit renders at DPR 2; GTK scales the page × 0.75 each frame (one more bilinear pass) | `frontend/src/App.svelte:1110` | The one unavoidable difference (plan) |
| Rest raster size | `round(BASE·deviceScale)` device px in a BASE box → BASE·1.5 physical px after the composite | `frontend/src/lib/icon-raster.js:57` | Non-integer at some sizes (45 → 67.5); Qt must pick a rounding |
| Hysteresis units | Device px at `deviceScale` (2) | `frontend/src/App.svelte:4774` | At 1.5 the thresholds are 0.375 / 0.75 physical px |

## 20. Icon raster pipeline — retired by the port

Retired by the port: replaced by mipmapped textures; the rest exact-size raster
is kept. Listed so the master's look and the rest raster are reproduced, and so
nothing below is ported by accident.

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Master | 512 px square (`ICON_RASTER_PX`), contain-fit centred; source decoded through `<img>` | `frontend/src/App.svelte:1123`, `frontend/src/App.svelte:1152` | KEPT as the host master |
| Pre-shrink | Fit factor `k < 0.5` (source > 1024 px) → area resample to the fitted size first | `frontend/src/App.svelte:1183` | KEPT |
| Upscale path | Sources under 512 px go through one `drawImage` with `imageSmoothingQuality: 'high'` (Skia) | `frontend/src/App.svelte:1169` | KEPT: theme lookups often return 48–256 px PNGs (open question 6) |
| SVG size | `naturalWidth || 512`; SVG rasterises at the fitted size | `frontend/src/App.svelte:1171` | Open question 5 |
| Area resample | Separable, premultiplied, fractional edge coverage; `footprint` widens each window | `frontend/src/lib/icon-raster.js:131` | KEPT for the rest raster |
| Ladder | `min = max(8, round(BASE·dpr))`, `max = round(FACE_MAX·dpr)`, step `max(px + 1, round(px·1.06))`; at defaults/dpr 2: 100 106 112 119 126 134 142 151 160 170 180 | `frontend/src/lib/icon-raster.js:54` | Retired |
| Rung choice | Highest rung ≤ `BASE·scale·dpr + 0.5` (upsample only) | `frontend/src/lib/icon-raster.js:74` | Retired; rest and full zoom are 1:1 |
| Warm rungs | Rungs above rest built one per idle callback (timeout 500, fallback 32 ms timer), gated by `rasterMotionBusy` | `frontend/src/App.svelte:1576` | Retired |
| Worker | `icon-raster.worker.js` does the area resample off-thread; master sent once | `frontend/src/lib/raster-worker-client.js:1` | Retired |
| Idle refine | 16 ms after a held magnification: exact `floor(BASE·scale·dpr)` rasters, published together; tremor slack `keepRefinedRaster` | `frontend/src/App.svelte:1403` | Retired (trilinear mips cover it) |
| Mip sweep | 180 ms after a ladder / footprint change | `frontend/src/App.svelte:1361` | Retired |
| Kill switch | `__iconPipeline(false)` pins raw 512 masters | `frontend/src/App.svelte:1301` | Dev only |

## 21. Input handling

### 21a. Hover keep-zone

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Listeners | `mousemove` (passive) and `mouseleave` on the document root, not `.dock` | `frontend/src/App.svelte:4673` | The keep-zone is the input region (INPUT_HOVER_H), taller than `.dock` |
| Keep-zone | The compositor input region (5b); the host tests raw motion against it | `frontend/src/App.svelte:887` | |
| Host leave | `pointerLeft()`: clears startup pointer, `hostPointerInside = false`, `hostCrossingsSeen = true`, `resetZoom()` | `frontend/src/App.svelte:755` | Primary leave trigger |
| Host enter | `seedPointer(x, y)` → same path as a move (hover intent included) | `frontend/src/App.svelte:745`, `frontend/src/App.svelte:2275` | Stationary pointer after an edge reveal |
| Veto | Once the host has spoken, a DOM move while the host says outside is ignored | `frontend/src/App.svelte:2302` | Grab-routed motion beside the plate |
| DOM leave | Ignored while the host says inside; else `resetZoom()` | `frontend/src/App.svelte:2570` | Fallback only |
| Frozen | No hover during drag, fall, commit, external drag, drop settle, profiler sweeps | `frontend/src/App.svelte:2293` | |

### 21b. Pointer and keys

| Input | Exact behaviour | Source | Parity note |
|---|---|---|---|
| Any press on the dock | Record `lastPressAt`; dismiss the native menu; dismiss the popup unless the press is on the popup's own icon column (on-column test) | `frontend/src/App.svelte:3673` | |
| Left click on icon | Swallow after drag; dismiss menu; not exiting → `primary(g)` | `frontend/src/App.svelte:4394` | |
| `primary` | Stack arrow → close; folder → open stack; not running → bounce + `{launch, app_id}`; ≥ 2 windows → popup toggle (keeps a hover-opened popup if the press came within `max(250, thumbnail_dwell_ms)` ms of opening); 1 window → active ? `minimize` : `activate`, then dismiss popup | `frontend/src/App.svelte:3222` | |
| Middle click | `auxclick` button 1: folder → `{openfolder, id}`; app (not `surfboard-settings-surface`, not window-scoped) → `{launch, app_id}` (no bounce) | `frontend/src/App.svelte:3282` | |
| Right click on icon | `openMenu` (section 22b); separator → dock menu with remove | `frontend/src/App.svelte:4788`, `frontend/src/App.svelte:4761` | |
| Right click elsewhere | Edge strip on an app column → app menu; else dock menu at `offsetX = clientX − innerWidth/2`, new-separator index `dropIndex(clientX)` | `frontend/src/App.svelte:3744` | |
| Wheel on icon | Groups with ≥ 2 windows: `preventDefault`; accumulate `deltaY` per key, clamp ±60, step at \|acc\| ≥ 40, cooldown 150 ms; direction sign; next from the active window (else index 0), wrapping; `{activate, uuid}`; another group's popup dismissed | `frontend/src/App.svelte:4635` | `deltaY` units (open question 4) |
| Edge strip (ZPR-10) | `clientY ≥ innerHeight − (PAD_BOTTOM + bottomFill)`, not on an `.icon`: routes click, wheel, menu and press dim to the icon column above; on-column = within half the visual width (`iconColumnAt`, magnified widths, separators SEP_W) | `frontend/src/App.svelte:3699`, `frontend/src/App.svelte:3728` | |
| Escape | Stack open → `closestack`; pending menu → dismiss; drag → abandon | `frontend/src/App.svelte:4407` | |
| Window leave / cancel | Cancel stack press, clear press dim, dismiss a pending menu, abandon a drag | `frontend/src/App.svelte:4387` | |
| Hit targets | `.icon` BASE box (translated) ∪ magnified face; hidden dock and pre-startup row take no pointer events | `frontend/src/App.svelte:5166`, `frontend/src/App.svelte:4927` | |
| Native drag ghost | `preventDefault` on icon pointerdown and `dragstart` | `frontend/src/App.svelte:4059`, `frontend/src/App.svelte:4680` | Web-only |

## 22. Popups and menus (host-driven surfaces)

### 22a. Thumbnail popup

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Eligible | Not separator, helper available, windows ≥ 2 (≥ 1 with the single-window toggle) | `frontend/src/lib/thumbnail-session.js:7` | |
| Dwell | `behavior.thumbnail_dwell_ms` (350) on the nearest tile; not while a menu, drag or drop is active | `frontend/src/App.svelte:3401` | |
| Grace | `behavior.thumbnail_grace_ms` (250) after the pointer leaves the popup's icon, unless the helper reports hover inside | `frontend/src/App.svelte:3526` | |
| Click grace | `max(250, dwell)` | `frontend/src/App.svelte:965` | |
| Open | Closes an open stack first; hides the name tooltip; `{type:'thumbs', spec}` | `frontend/src/App.svelte:3433` | |
| Spec | `{token, offsetX: restCentre, arrowOffsetX: liveCentre, bottom: TOOLTIP_ANCHOR_BOTTOM, icon, thumbnailWidth 280, thumbnailHeight 160, tileGap 16, panelPadding 12, windows:[{uuid, title, minimized, active}]}` | `frontend/src/App.svelte:3458` | |
| Update | `{type:'updatethumbs', spec}` when the spec key (incl. margin, zoom on/off, tooltip offset) changes; closes if the group is gone | `frontend/src/App.svelte:3600` | |
| Events | `thumbEvent`: `unavailable` (feature off), `exit`, `hover {inside}`, `pick {id}` with token check; `activate:` → activate + dismiss, `close:` → close, popup stays | `frontend/src/App.svelte:3562` | |
| Hard dismiss | Click, scroll on another group, menu, drag, drop, hide, stack opening | `frontend/src/App.svelte:3554` | |

### 22b. Context menus

| Item | Exact value / definition | Source | Parity note |
|---|---|---|---|
| Icon menu | Token, generation; `menuZone = [WHOLE_BAND]`; optional Recent Files wait (120 ms gate) then one rAF; re-resolve the group; `{type:'menu', spec:{token, offsetX: restCentre, bottom: bottomFill + ENVELOPE_H + 8, kind:'icon', tooltipBottom, tooltipHeight, arrowOffsetX: liveCentre, name, items}}` | `frontend/src/App.svelte:3306` | |
| Dock menu | `{token, offsetX, bottom, kind:'dock', tooltipBottom, tooltipHeight, items: dockMenuItems(...)}` incl. the 64 × 64 PNG data URI of `app-icon.png` | `frontend/src/App.svelte:3644`, `frontend/src/App.svelte:77` | Port must supply the header icon |
| `tooltipHeight` | `max(1, ceil(tooltipEl.offsetHeight || TOOLTIP_H))` | `frontend/src/App.svelte:3362` | |
| Results | `menuResult(id, token)` ignored unless token current; dispatch table | `frontend/src/App.svelte:3758` | |
| Zones | `menuZone(zone, token)` spans replace the whole band | `frontend/src/App.svelte:528` | |
| Close | Generation bump, recents cancelled, zone cleared, popup dwell re-armed; zoom untouched | `frontend/src/App.svelte:3366` | |

## 23. Host messages

### 23a. Frontend → host (`toRust`, `frontend/src/App.svelte:64`)

| Type | Fields | Feature | Cadence | Source |
|---|---|---|---|---|
| `ready` | — | startup | once | `frontend/src/App.svelte:777` |
| `plate` | `w, h, snap` | plate | per frame while hovering, deduped | `frontend/src/App.svelte:2374` |
| `input` | `w, h` | input region | per change, deduped | `frontend/src/App.svelte:2387` |
| `layout` | `w, h, zone, margin` | window size | per change, deduped | `frontend/src/App.svelte:3169` |
| `mingeom` | `rects[{uuid,x,y,w,h}]` | KWin minimize target | per change, deduped | `frontend/src/App.svelte:2410` |
| `tooltip` | `visible, cx, w, h, bottom, name` | tooltip | ≤ 1 per frame, deduped | `frontend/src/App.svelte:2828` |
| `slideprogress` | `generation, p, travel` | slide | per frame, deduped | `frontend/src/App.svelte:346` |
| `revealready` | `generation` | reveal gate | per reveal | `frontend/src/App.svelte:690` |
| `revealfinished` | `generation` | reveal gate | per reveal | `frontend/src/App.svelte:415` |
| `hidefinished` | `generation` | hide | per hide | `frontend/src/App.svelte:433` |
| `startupdone` | — | startup layout settled | once | `frontend/src/App.svelte:1017` |
| `startuprevealstarted` | — | startup dance | once | `frontend/src/App.svelte:1711` |
| `startuprevealdone` | — | startup dance | once | `frontend/src/App.svelte:1023` |
| `thumbanchor` | `offset_x` | popup arrow | per frame, quarter px | `frontend/src/App.svelte:3495` |
| `menuanchor` | `token, offset_x` | menu arrow | per frame, quarter px | `frontend/src/App.svelte:3523` |
| `stackanchor` | `id, offset_x` | stack pointer | per frame, quarter px | `frontend/src/App.svelte:3500` |
| `stack` | `id, offset_x, bottom` | folder open | on click | `frontend/src/App.svelte:3232` |
| `closestack` | — | folder close | on click / Escape / popup | `frontend/src/App.svelte:3225` |
| `stackhelper` | `warm` | stacks process | on change | `frontend/src/App.svelte:3513` |
| `launch` | `app_id` | launch | on click | `frontend/src/App.svelte:3243` |
| `launchaction` | `app_id, action` | desktop action | menu | `frontend/src/App.svelte:3840` |
| `activate` / `minimize` / `close` | `uuid` | window control | click / wheel / menu / popup | `frontend/src/App.svelte:3265` |
| `openfolder` | `id` | folder | middle-click / menu | `frontend/src/App.svelte:3285` |
| `menu` / `closemenu` | `spec` / — | menus | on open / press | `frontend/src/App.svelte:3345` |
| `recentfiles` | `request_id, app_id` | menu recents | per menu | `frontend/src/lib/recent-requests.js:38` |
| `thumbs` / `updatethumbs` / `closethumbs` | `spec` / `spec` / — | popup | on change | `frontend/src/App.svelte:3455` |
| `reorder` | `order` (pin ids) | drag | on release | `frontend/src/App.svelte:4184` |
| `reorderdrag` | `on` | drag (host holds visibility) | start / end | `frontend/src/App.svelte:3982` |
| `pindrop` | `uris, at` | external drop | on drop | `frontend/src/App.svelte:4588` |
| `pin` / `removepin` | `app_id` / `id` | pins | menu | `frontend/src/App.svelte:3848` |
| `addseparator` | `at` | dock menu | menu | `frontend/src/App.svelte:3773` |
| `dockmode` | `mode` | float mode | menu | `frontend/src/App.svelte:3635` |
| `editpin` | `id, offset_x, bottom, focus` | rename / icon dialog | menu | `frontend/src/App.svelte:3906` |
| `setpresentation` | `id, name, icon, validate_icon:false` | resets | menu | `frontend/src/App.svelte:3934` |
| `reloadpresentationicon` | `id` | pin icon | menu | `frontend/src/App.svelte:3920` |
| `stacksettings` | `id, change` | folder menu | menu | `frontend/src/lib/folder-menu.js:85` |
| `openuri` | `app_id, uri` | places / recents | menu | `frontend/src/App.svelte:3852` |
| `mpris` | `verb, player` | media | menu | `frontend/src/App.svelte:3860` |
| `windowalldesktops` / `windownewdesktop` / `windowdesktop` / `windowmove` / `windowresize` / `windowstate` | see source | window menu | menu | `frontend/src/App.svelte:3873` |
| `opensettings` / `setrecentsenabled` / `setthumbssingle` | — / `enabled` / `enabled` | dock menu | menu | `frontend/src/App.svelte:3808` |
| `inspector` / `reloaddock` / `restartsurfboard` | — | dev menu | menu | `frontend/src/App.svelte:3781` |
| `set{surface,layout,behavior,menu}settings` | `settings` | settings API | on update | `frontend/src/App.svelte:610` |

### 23b. Host → frontend (`window.__dock`, `frontend/src/App.svelte:485`)

| Entry | Effect | Source | Parity note |
|---|---|---|---|
| `setTasks(t)` / `setPins(p)` | Stored, applied together in the next rAF | `frontend/src/App.svelte:496` | One apply per frame |
| `setAppMeta(m)` | Merged immediately; always precedes the `setTasks` that needs it | `frontend/src/App.svelte:503` | |
| `stackState(s)` | Arrow, anchor, stack zone; an opening dismisses the popup | `frontend/src/App.svelte:486` | Called via `src/stacks.rs:392` |
| `dropResult(added, already)` / `pinResult(already)` | Flash, gap close / landing | `frontend/src/App.svelte:512` | |
| `menuResult(id, token)` / `menuZone(zone, token)` | Menu dispatch / tooltip spans | `frontend/src/App.svelte:526` | |
| `setMode(m)` | Float mode restore, no echo | `frontend/src/App.svelte:533` | |
| `setDesktops` / `setPlayers` / `setPlaces` | Immediate | `frontend/src/App.svelte:535` | |
| `setOutputScale(s)` | Fractional scale | `frontend/src/App.svelte:549` | Not needed by Qt for rasters |
| `setIconsStacked()` | Releases the startup reveal | `frontend/src/App.svelte:554` | |
| `setRecentFilesConfig`, `setMenuSettings`, `setStackDefaults`, `recentFilesResult` | Menu inputs | `frontend/src/App.svelte:555` | |
| `thumbEvent(e)`, `setThumbsConfig(c)` | Popup | `frontend/src/App.svelte:588` | |
| `setSurfaceSettings`, `setLayoutSettings`, `setBehaviorSettings` | Replace the snapshot | `frontend/src/App.svelte:598` | |
| `get*` / `update*Settings` | Read / patch-and-send | `frontend/src/App.svelte:602` | |
| `setVisibilityState(hidden, gen)` | Section 17 | `frontend/src/App.svelte:627` | |
| `startVisibilityReveal(gen, x, y)` | Section 17c; returns bool | `frontend/src/App.svelte:694` | |
| `seedPointer(x, y)` / `pointerLeft()` | Section 21a | `frontend/src/App.svelte:745` | |
| `setSlideStall`, `setRevealDebug`, `setHoverDebug` | Debug / test scaffolds | `frontend/src/App.svelte:735` | |

`__dock.matchResult` is called by the host (`src/main.rs:4212`) but not defined
in App.svelte.

## 24. Behavioural rules that are easy to miss

One-frame guards:

- First zoom frame from rest is the rest pose; the plate gets no lead on it
  (`frontend/src/App.svelte:2050`, `frontend/src/App.svelte:2473`).
- Reveal holds `slideprogress 1` and `revealfinished` one frame past the last
  icon frame, so the plate never shows without icons
  (`frontend/src/App.svelte:404`).
- Hide swaps to the hidden class one frame after the fully off-screen frame
  presents (`frontend/src/App.svelte:419`).
- `startVisibilityReveal` swaps the hidden class for the identical inline pose
  in one synchronous flush (`frontend/src/App.svelte:700`).
- A tile change while hovering recomputes the hover pose before the new row
  renders (`frontend/src/App.svelte:3063`).
- A structural width change while hovering reschedules recompute rather than
  sending the rest plate (`frontend/src/App.svelte:3119`).
- Drop landing removes the placeholder in the same update that adds the pins
  (`frontend/src/App.svelte:3056`).
- `persistOrder` adopts the new pin order locally before the host echoes it
  (`frontend/src/App.svelte:4178`).
- `setAppMeta` lands before the `setTasks` referencing it; one tile group per
  `app_id` (`frontend/src/App.svelte:500`).
- `magnifying` is derived from `scales`, not tracked, so every teardown path
  restores the transitions (`frontend/src/App.svelte:1817`).

Transitions deliberately disabled:

- While magnifying: icon, raster, face (per-frame writes plus a transition is
  a ~62 ms lag) (`frontend/src/App.svelte:5106`).
- Rest raster box: no transition, or the box swap pulses
  (`frontend/src/App.svelte:5293`).
- Badge: never (wobble, trailing) (`frontend/src/App.svelte:5410`).
- `.dock`: the slide is JS so the plate can share its clock
  (`frontend/src/App.svelte:4920`).
- Row slide and dots: off until startup done
  (`frontend/src/App.svelte:4977`, `frontend/src/App.svelte:5374`).
- Icon transform during the two-frame drag handoff
  (`frontend/src/App.svelte:4984`).
- Flip: 0 ms during drag and before startup done
  (`frontend/src/App.svelte:4747`).
- Press darkening: instant (`frontend/src/App.svelte:5326`).

Generations and tokens:

- Slide: `slideGeneration`; finish callbacks bail on mismatch or a changed
  target (`frontend/src/App.svelte:412`, `frontend/src/App.svelte:430`).
- Reveal: `visibilityRevealGeneration`; `startVisibilityReveal` refuses a
  mismatch (`frontend/src/App.svelte:696`).
- Menus: `menuOpenGeneration` plus a session token per menu; results and zones
  need the current token (`frontend/src/App.svelte:3335`).
- Popup: a token per session; picks re-resolve the live group and keep the
  original window set (`frontend/src/lib/thumbnail-session.js:40`).
- Recent Files: request ids, app-id check, 120 ms timeout
  (`frontend/src/lib/recent-requests.js:9`).
- External drag depth counter (`frontend/src/App.svelte:4424`).

Other:

- Launch bounces keep running while the dock is hidden; the bouncing icon is
  parked an extra clearance below the edge so it never shows, and is mid-cycle
  on reveal. Nothing toggles opacity or visibility
  (`frontend/src/App.svelte:908`).
- A streamed hide eases the zoom out WITH the slide; it never hard-resets the
  pose (that was the dodge glitch) (`frontend/src/App.svelte:651`).
- An edge reveal with a pointer arms the zoom during the slide; physical input
  stays host-gated until `revealfinished` (`frontend/src/App.svelte:717`).
- After a drag release the zoom waits for the next real pointer move
  (`frontend/src/App.svelte:4271`).
- The plate width is the sum of the icons' rendered widths plus padding, by
  construction (`frontend/src/App.svelte:2458`).
- Tile selection uses the raw cursor; only geometry is smoothed
  (`frontend/src/App.svelte:2491`).
- Click on the popup's own icon right after a dwell keeps it open
  (`frontend/src/App.svelte:3251`).
- The canonical `tiles` order wins over the on-screen order, except mid-drag,
  when the arrangement is held and only tile data refreshes
  (`frontend/src/App.svelte:3004`).
- `mingeom` uses rest geometry and is not sent mid-drag
  (`frontend/src/App.svelte:2395`).

## 25. Web-only workarounds the port drops

Do not port these; each fixed a WebKit or GTK limitation.

1. ImageBitmap-owned pixels painted into `<canvas>` — WebKit pruned decoded
   `<img>` data and re-decoded every icon on reveal (~210 ms)
   (`frontend/src/App.svelte:1083`).
2. Mip ladder, area resample in a worker, warm rungs, idle refine —
   bilinear minify shimmer on composited canvas layers
   (`frontend/src/App.svelte:1092`, `frontend/src/App.svelte:1390`).
3. Mip `footprint` band-limit and `outputScale` / `rasterScale` — WebKitGTK
   rasters at DPR 2 and GTK composites × 0.75 (`frontend/src/App.svelte:1110`).
4. `(resolution)` media-query DPR watcher — no DPR change event
   (`frontend/src/App.svelte:1127`).
5. FACE_MAX raster box scaled down plus the `.resting-raster` box swap —
   per-frame SVG re-raster and shadow re-blur (`frontend/src/App.svelte:903`,
   `frontend/src/App.svelte:5242`). Keep its visible shadow result (3c).
6. Badge FACE_MAX box with `--badge-mul` — upsampled pill read soft
   (`frontend/src/App.svelte:5392`). Keep the geometry.
7. Relayer display toggle one rAF after magnification ends — WebKit kept a
   crisper composited-layer state that aliased under the downscale
   (`frontend/src/App.svelte:1829`).
8. GPU-canvas 128 × 128 line rebuild — translucent icons double-composited
   on zoom-out (`frontend/src/App.svelte:1310`).
9. `getBoundingClientRect` measurement and `--snap-x/y` vars — the CSS centring
   chain summed to fractional offsets; QML can compute grid positions directly
   (`frontend/src/App.svelte:1879`). Keep the outcome (section 14).
10. Permanent `will-change: transform` on `.dock`, and the follower kept out of
    `.dock` because of it — layer demote and re-raster at slide end
    (`frontend/src/App.svelte:4917`, `frontend/src/App.svelte:4873`).
11. No opacity / visibility on the hidden dock — WebKitGTK/KWin compositing
    corruption across reveals (`frontend/src/App.svelte:4928`).
12. Document-level hover listeners and the DOM `mouseleave` fallback — WebKit
    withheld `mouseleave` for seconds (ZPR-29) (`frontend/src/App.svelte:4662`,
    `frontend/src/App.svelte:2567`). The host `pointerLeft` / `seedPointer`
    protocol stays; re-check under Qt.
13. Two-rAF reveal prepare — wait for WebKit to wake and cross a frame
    boundary (`frontend/src/App.svelte:681`). The `revealready` protocol stays.
14. Pre-mounting tiles before the startup slide — the ~80 ms Svelte mount
    landed inside the slide (`frontend/src/App.svelte:1061`).
15. `getAsString` drop path and `extractUris` HTML scraping — WebKitGTK
    returns `''` from `getData` and hides the uri-list; the host reads the GDK
    file list (`frontend/src/App.svelte:4613`, `src/drop_files.rs:1`).
16. `preventDefault` on icon pointerdown / `dragstart` — WebKit's native image
    drag ghost (`frontend/src/App.svelte:4059`, `frontend/src/App.svelte:4403`).
17. No pointer capture during reorder — capture acted as a grab and the drag
    never released (`frontend/src/App.svelte:3943`). Re-check Qt grab semantics.
18. Hidden DOM `.tooltip` used only to measure text
    (`frontend/src/App.svelte:4997`).
19. `.icon-enter` 20 px padding / −20 px margin — room for the `blur()` filter
    inside the layer (`frontend/src/App.svelte:5194`). A QML blur still needs
    padding.
20. Separate press-darken wrapper — `none brightness()` is an invalid filter
    list (`frontend/src/App.svelte:5323`).
21. `appIconMenuUri` canvas downscale — the Qt menu helper takes only data
    URIs (`frontend/src/App.svelte:73`). The 64 × 64 PNG header must still be
    supplied.
22. Coalescing `setTasks` / `setPins` into one rAF apply — each host push was
    its own synchronous JS flush (`frontend/src/App.svelte:464`). Keep one
    apply per frame if enter timing must match.

Dev-only tooling (not part of parity): `__magProfile`, `__magMatrix`,
`__revealProfile`, `__zoomRamp`, `__ttNudge`, `__dockDebug` overlays (red
input rect `rgba(255,60,60,…)`, blue strip `rgba(70,150,255,…)`),
`__iconShadow`, `__bounce`, `__iconPipeline`, hover and reveal tracers,
`SURFBOARD_SLIDE_STALL_MS` busy-wait (`frontend/src/App.svelte:713`). Dead
code: `togglePin` (`frontend/src/App.svelte:3271`), `setTooltip`
(`frontend/src/App.svelte:2528`).

## 26. Open questions

1. **Icon shadow size at the rest ↔ magnify box swap.** `.icon .ico` always
   carries the `(1 + BUMP)`-scaled filter. The rest path renders it unscaled
   (key 12.6 / 18 px at defaults); the FACE_MAX path renders config × scale
   (≈ 7 / 10 px just past the swap, back to 12.6 / 18 px only at peak zoom).
   Derived from CSS, not measured. Confirm on a capture whether the hovered
   icon's shadow shrinks as it starts to grow, and whether the port reproduces
   that or the user's call is continuous.
2. Which face `system-ui` resolves to in WebKitGTK here, and whether it has
   weight 660 and an `opsz` axis. It drives tooltip width, badge digits and
   the fallback letter.
3. Tooltip width match: WebKit's `offsetWidth` rounding and its trailing
   letter-spacing versus Qt font metrics (`w` is quantized by `ceil(+4)`).
4. WebKitGTK wheel `deltaY` per notch and per touchpad event; `WHEEL_STEP` 40
   was tuned against it. Slice 3: a continuous axis value v is 2.5·v (rig,
   fake axis input); a notch is taken as 40 (one line step). Qt: 12·v and 120.
5. `naturalWidth` of a viewBox-only SVG in WebKit (0 → 512 square fallback, or
   300 × 150): sets the aspect of the contain fit.
6. The upscale filter WebKit's `drawImage` (quality `high`) applies to
   sub-512 PNG sources before the area resample; the host master must match.
7. Flip easing: port exact `cubicOut`, or the 11-segment piecewise-linear
   sampling Svelte actually plays?
8. Crisper icons at true 1.5 versus emulating the × 0.75 composite (plan's
   open decision).
9. `animationiteration` replacement: bounce linger must end exactly at a cycle
   boundary in the QML evaluator. Slice 3: `nextBoundary` in
   `stacks/ui/dock/lib/keyframes.mjs`, tested.
10. CSS `brightness(0.72)` colour space in WebKit (sRGB per channel assumed).
11. Rest raster rounding for icon sizes where `BASE × 1.5` is fractional.
12. Whether the port keeps the per-icon resting / magnify hysteresis at all
    once mipmaps replace the box swap (it only matters for the shadow and the
    rest raster handoff).
13. Startup spring residual (≈ 0.04 px) held by `fill: both` until cancel:
    harmless, but a port that ends at exact identity differs by that much.
14. `.count-label` comment says 0.75 px lift; the code uses −0.5 px.
15. `TOOLTIP_H` (20 + 2·pad_y) feeds window headroom and the menu fallback,
    while the measured body is 18 + 2·pad_y.
16. `rowCx` is rounded but the zoom and hit-test centre is exact
    `innerWidth / 2`; the rest snap hides the up-to-½ px difference at rest,
    not while magnified.
17. Launch timeout expiry removes the bounce class without linger, so the icon
    can snap from mid-air. Intended? Checked in the parity rig on 2026-10-31.
    Untouched launches end at rest, both when killed and when timed out; a
    settled shot cannot show whether the icon snapped or finished its arc. A
    mid-air pose seen once came from the rig seeking the animation. The port
    lands on every end; see "Fix in the port" in
    [qml-dock-port.md](qml-dock-port.md).
18. A bouncing icon cannot show the pin flash (selector specificity).
    Intended?
19. Empty dock: "no windows" text is wider than the `2·PADX` plate.
