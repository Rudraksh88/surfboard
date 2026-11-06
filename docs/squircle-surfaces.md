# Squircle surfaces

The dock plate uses one canonical squircle geometry for painting, input, and
compositor blur. Keeping those three representations in sync is the important
part of this feature: a custom visible path alone still leaves rectangular hit
testing and rectangular or leaking blur.

This is the canonical surface-shape architecture for the project, not a cosmetic
one-off. New native frosted surfaces should reuse its geometry contract and the
appropriate toolkit-specific masking path instead of introducing independent
rounded rectangles.

## Geometry

The source geometry lives in `src/bin/surfboard_plate/shape.rs`:

- corner radius: `28px`
- cubic handle factor: `0.8 * radius`
- four cubic Bezier corners joined by straight edges
- radius clamped to half the available width and height for small surfaces
- `flat_bottom` for docked mode: preserve both top curves, extend the vertical
  sides to the allocation edge, and place the bottom path leg just beyond the
  clip so the flush style has no lower outline

`append_path()` emits the exact Cairo path used for the plate fill and both
outlines. `region_spans()` samples the same cubic curve, scan-converts it into
horizontal integer spans, and merges adjacent identical rows. The resulting
rectangles are suitable for both Cairo/GDK regions and Wayland `wl_region`
requests without sending a rectangle for every pixel. Input keeps this outer
region. Compositor blur can use an inset scan conversion: Dual reaches the
surface boundary, while Glass begins at half its outer stroke width, matching
the outermost painted edge.

Do not independently approximate the corners with CSS `border-radius`, circular
arcs, or a second set of constants. Any visual or tuning change belongs in the
canonical geometry and must be reflected by both path and region tests.

## Adaptive dock layout

The squircle path and the layout surrounding its contents are separate geometry
layers. `frontend/src/lib/dock-geometry.js` owns the latter. It accepts semantic
inputs (icon size, spacing, top/bottom padding, indicator size and bottom offset,
and related gaps). Each setting is an independent absolute pixel value.

Current default output:

- resting icon: `50px`
- top plate padding: `16px`
- icon-to-indicator gap: `6px`
- indicator: `4px`
- clearance below the indicator: `6px`
- bottom plate padding: `16px` (`6 + 4 + 6`)
- total plate height: `82px` (`16 + 50 + 16`)
- side padding: `16px`; tile gap: `20px`; separator width: `14px`

Changing icon size leaves spacing and padding unchanged. Plate height is always
derived as `icon size + top padding + bottom padding`, while row width is derived
from icon/separator widths, tile gaps, and side padding.
Equal X and Y padding therefore produces uniform visible clearance. The
indicator is anchored to the plate's bottom edge; `indicatorBottomOffset` moves
it toward or away from that edge without changing plate height. Its icon gap is
an output of bottom padding, indicator size, and bottom offset. Horizontal tile
widths and centers continue through `restRow()`, so icon-count, separator, and icon-size changes
retain a centered row without separately tuned plate dimensions.

Rust owns the normalized semantic inputs while the frontend is authoritative
for their live derived geometry and sends the resulting height, margin, and
exclusive zone to the native helper as one layout update. The helper stays
unmapped at a `1x1` sentinel size until the first authoritative size arrives;
it has no logical default height or independent runtime margin.

## Plate rendering

`src/bin/surfboard-plate.rs` renders the plate in a GTK `DrawingArea`:

1. Fill the outer squircle with the translucent plate tint.
2. Render either the dual outline or the layered Glass treatment.
3. For Glass, begin the additive rim and bloom at the dark stroke's inner edge.

The previous nested GTK boxes and rounded CSS borders were removed because GTK
rounded rectangles cannot express this cubic shape. The plate still uses its
existing width animation; every applied size queues a redraw and updates the
matching regions. Docked mode uses the exact logical plate height at bottom
margin zero and switches the canonical geometry to `flat_bottom`. It no longer
grows the surface by one radius and moves that extension offscreen.

The helper also forces `border-radius: 0` on GTK's toplevel and decoration CSS
nodes. This does not square the plate itself; it prevents the desktop GTK theme
(Breeze currently supplies a `5px` radius for `window.csd`) from clipping the
already-shaped Cairo buffer a second time. Without the reset, docked client
color and outlines acquire small rounded lower corners even though the separate
compositor blur mask is flat.

## Surface regions

`src/bin/surfboard_plate/wayland_mask.rs` applies the scan-converted spans to:

- the GDK input region, via `GdkSurface::set_input_region()`
- KWin's compositor blur region
- legacy KWin background contrast when that protocol is available

Both regions use the plate's full silhouette. The blur region no longer insets
to the Glass outline: Better Blur's alpha pass (below) blurs only inside the
region's bounding box, so it has to reach the outermost painted pixel, and the
squircle fallback discards the client region anyway.

The Wayland objects target GTK's actual `wl_surface`. They therefore wrap GTK's
existing `wl_display` in wayland-client guest mode; creating a second Wayland
connection would make the surface object unusable on that connection.

Protocol selection is runtime negotiated:

- KWin 6.7+: `ext_background_effect_v1` from wayland-protocols staging
- older KDE/KWin: `org_kde_kwin_blur` with optional
  `org_kde_kwin_contrast`

The modern protocol applies its region on the next `wl_surface.commit`. The
plate queues GTK damage after initial attachment and leaves the commit to GTK;
code outside GDK must not manually commit a GDK-owned surface.

If no supported compositor protocol exists, the visible squircle and GDK input
mask still work. Only compositor frost degrades. Empty regions are never sent
to the legacy protocol because an empty legacy blur region may mean the whole
surface.

### GTK 4.24 owns the background effect (package release 104)

GTK 4.24 (from the 4.23 series) creates its own
`ext_background_effect_surface_v1` for every surface it maps, and a second
object on the same `wl_surface` ends the connection with a protocol error
on KWin 6.8. Under GTK 4.23+, `wayland_mask` therefore creates no effect
object of its own. Each helper window's only child is a `BlurRegion`
widget, drawn first. It expresses the same spans as render content: a
copy of the transparent background, pasted, blurred at radius 20 and
filled with the span rectangles. GDK computes exactly those pixels as the
region and sends them on its own object. The client's pixels do not change.
Older GTK keeps the direct protocol path above.

The diagnosis, rejected alternatives, evidence (exact regions,
bit-identical shots against the direct path, cost) and rig lessons are in
[gtk-4.24-kwin-6.8-upgrade.md](gtk-4.24-kwin-6.8-upgrade.md).
`SURFBOARD_BLUR_REGION_DEBUG=1` logs each span list handed to GTK.

### Better Blur DX alpha pass (2026-10-21)

When the loaded effect reports `alpha-threshold-rim` and its alpha mask is on,
the host (`src/plate_blur.rs`) publishes `surfboard-plate` over D-Bus as kind
`alpha-threshold` with `T` = the plate's fill opacity and `inset` = where its
paint starts inside the surface (`blur_mask_inset()`: half the Glass ring's
width, 0 for Dual). The effect then shapes the plate's blur by the plate's own
pixels: `alpha / T` inside, the share of each antialiased edge pixel the
painted outline covers on the rim, capped on straight edges by each pixel's
overlap with the surface rect inset by `inset` (`alpha-threshold-inset`; the
side flush with the screen edge, a docked plate's bottom, is not capped).
Drawn plate and blur can no longer disagree at the corners, whatever the
radius, corner handle or dock mode, and the plate shapes its blur the same way
the stacks' Fan and Grid do. The host republishes on every surface-settings
snapshot (`T` and `inset` follow the settings) and on the effect's
`surfaceShapesReset`, which it emits on every load, so an effect reload or
KWin restart picks the shape up again.

Why: the squircle pass below draws its own superellipse, matched to the
plate's cubic corner only at 45°. Everywhere else on the arc it lies outside
the cubic, by up to 0.28 device px about 23° from each edge (radius 32, scale
1.5); its radius ignores the Glass ring's half-width, and its 1.5 px feather
reaches past cairo's antialiasing. The inset cap is needed because the Glass
ring (0.64 logical px) is thinner than a device pixel: on a straight edge no
pixel shows its full alpha, so the alpha alone over-covered the outermost
pixel (0.79 blur where the paint covers 0.50 on the darker sides); along a
curve the ring crosses pixels at every phase and the alpha is exact.

Measured in the headless rig over a noise wallpaper, against the plate's own
path rasterised 8×8 supersampled, edge pixels the paint half covers (0.50):

| | corners: blurred px outside | vertical sides | top / bottom |
| --- | --- | --- | --- |
| squircle pass | 164 (up to 0.39) | 0.51 | 0.51 |
| own alpha | 0 | 0.79 | 0.58 |
| own alpha + inset cap | 0 | 0.51 | 0.51 |

The same holds for the real dock end to end, at an odd plate size, and docked
(where the screen-edge row keeps 0.99).

That left a very faint vertical line along the sides live, with every coverage
number above exact; the squircle pass had it too. Geometric coverage was the
wrong target. A pixel the outline covers by share f with paint of alpha α has
alpha a = f·α and should show `f·(paint + (1 − α)·blur) + (1 − f)·sharp`; the
compositor lays the paint over `c·blur + (1 − c)·sharp`, so the blur it needs
is `c = (f − a) / (1 − a)`. On the sides (f 0.50, a 0.40) that is 0.17, not
0.5: three times too much blur made the edge pixel darker than the bright
backdrop beside it, most where the ring is darkest. The effect now composites
rim pixels this way (fork `docs/surfboard-integration.md`, "The last faint
line"). Against that ideal composite the plate's edge pixels went from +0.36
(sides), +0.17 (top/bottom) and +0.11 (corners) to +0.04, +0.03 and −0.02,
and the line is gone live.

The squircle pass stays the fallback, selected by clearing the published
shape: an effect without `alpha-threshold-rim`, its alpha mask switched off,
or a fill below 0.05 opacity, whose alpha is too faint to carry the shape (a
fully clear plate would get no blur at all on the alpha pass). The kwinrc
override below is always written, so the fallback needs no further setup.

### Better Blur DX squircle pass (fallback)

Wayland blur regions are unions of integer rectangles and cannot encode
fractional edge coverage. The client-provided mask therefore preserves the
squircle's coarse geometry but aliases at its corners when rendered directly.
Our Better Blur DX fork adds a per-window **Squircle corner shape** override to
solve this at the compositor's final composite stage.

For `surfboard-plate`, configure:

- corner radius: `28px` (the same value as `shape::RADIUS`)
- mask kind: `squircle` while floating, `squircle-flat` while docked

This override deliberately transfers fractional boundary ownership from the
binary client region to Better Blur. The effect uses the full undecorated
surface as its coarse blur bounds, then applies a derivative-antialiased
superellipse SDF as the final screen operation. The dock supplies a fractional
plate-mask inset alongside the radius and exponent, allowing that SDF to match
a thin Glass outline instead of relying on a thick outline to cover excess
blur. Its exponent `3.1` closely approximates the plate's `K=0.8` cubic and its
`1.5` feather strengthens edge coverage without moving the geometric boundary.
The flat variant passes KWin radii in their native TL/TR/BR/BL order with both
lower values zero. It uses a one-sided vertical inset: Glass can still inset the
top and sides to its outer stroke without pulling blur away from the screen
edge. The host includes dock mode in its durable compositor-sync request, so a
style switch rewrites this override before asking KWin to reconfigure the
effect; live radius previews retain the currently applied corner mode.

The SDF runs only for windows whose override selects Squircle. It adds a small
amount of fragment work to the final plate composite, but does not add blur
passes, framebuffer allocations, CPU work, surface synchronization, or layout
work. Better Blur already filters the rectangular bounding texture, so moving
shape ownership to the full bounds does not increase the filtering footprint.
The Kawase blur remains substantially more expensive than this final mask.

Without the patched Better Blur effect, the standard binary compositor region
remains functional but may expose aliased corner pixels. The same client mask
must remain in place for protocol compatibility, fallback blur, and input
geometry.

### Runtime corner modes

The dock path expresses corner character through its cubic handle factor:

- regular circular rounding: `K = 4 * (sqrt(2) - 1) / 3`, approximately
  `0.55228475`
- current squircle: `K = 0.8`

These are runtime values exposed by the Appearance page. The dock is the source
of truth: `Config.surfaces` is normalized and
persisted, sent live to both GTK helpers, translated into Better Blur uniforms,
and followed by an effect reconfigure over D-Bus. Synchronization rewrites only
the `surfboard-plate` row and preserves unrelated Better Blur per-window
rules. It runs on a coalescing worker so slider traffic cannot block GTK.

The Settings UI has two independent controls:

- **Rounded radius** controls the corner extent.
- **Squircle-ness** controls the dock's cubic `K` value and the corresponding
  Better Blur superellipse exponent.

The Cairo plate radius and Better Blur radius are intentionally independent
settings (`radius` and `blur_radius`). The tuned defaults are 28 and 32
respectively; collapsing them would change the already matched outer fringe.
The cubic `K` and shader exponent remain coupled through this midpoint-matching
approximation:

```text
q = 0.5 + 0.375K
exponent = -ln(2) / ln(q)
```

The complete contract can be inspected with
`window.__dock.getSurfaceSettings()` and updated with
`window.__dock.updateSurfaceSettings({ plate: {...}, tooltip: {...} })`.
Existing shape changes require no
rebuild, reinstall, logout, or KWin restart. New surface topology still needs a
shader implementation. The conversion matches the cubic and superellipse at
their diagonal midpoint; it is intentionally an approximation rather than proof
that the two complete curves are identical.

### Independent surface classes

Native dock surfaces use separate executables so Better Blur DX can independently
include/exclude them and override radius, brightness, contrast, and saturation:

- `surfboard` - transparent WebKit icon layer
- `surfboard-plate` - GTK squircle plate
- `surfboard-tooltip` - GTK tooltip surface
- `surfboard-settings-surface` - per-toplevel id for the Settings WebView glass
- `surfboard-menu` - Qt context-menu helper
- `surfboard-thumbnailer` - Qt/QML task-thumbnail popup

The tooltip used to share the plate process and therefore inherited its larger
corner override. It now preserves the same mapped-offscreen lifecycle in
`src/bin/surfboard-tooltip.rs`, but exposes an independent KWin class and an
independent surface-style contract. Its Dual / Glass choice, tint, opacity,
outline colors, glass light bands, dark edge, and cubic `K` never read from the
plate. Dual deliberately keeps the historical circular-corner body; Glass uses
the configured cubic squircle around the body while retaining the same pointed
arrow geometry. The smaller surface has its own quieter glass defaults and
tooltip-local painter in `src/bin/surfboard_tooltip/paint.rs`.

Better Blur receives `PointedTooltipSquircleExponent` alongside the existing
pointed-mask geometry. The exponent is applied only when the window class is
`surfboard-tooltip`. The thumbnail popup paints its own or the plate's glass
with the stacks' painter since 2026-11-06 and is published over D-Bus instead:
`alpha-threshold` at its fill, or `pointed` with its own radius and corner
exponent without the alpha mask; its kwinrc `pointed` row is only the last
fallback ([thumbnail popup, Appearance](thumbnail-popup.md#appearance-2026-11-06)).

Show/hide fading is intentionally not part of this contract. GTK widget opacity
changes only client content; neither the KDE blur protocol nor
`ext_background_effect_v1` publishes a per-surface blur intensity, so Better
Blur remains fully opaque and produces the exact content/frost desynchronization
this work is meant to remove. The mapped surface therefore continues to show and
park atomically until a real compositor-controlled opacity channel exists.

Future native surface types should follow this process boundary when they need
distinct compositor policy.

Settings does not use this process split. Its related WebView is one normal
xdg-toplevel whose Wayland application id is changed per surface to
`surfboard-settings-surface`; the dock icon toplevel therefore remains under
the excluded `surfboard` class. The fixed 900x650 Settings window requests its
20px circular blur and input regions directly, while Better Blur's per-class
rounded SDF owns the fractional final edge. This preserves normal move,
minimize, activation, and stacking behavior without a backing helper process.

## Lifecycle and linking

gtk4-layer-shell assigns the layer-surface role while the window maps. Do not
request or manually realize the plate's GDK surface before `present()`. The mask
is attached from the first mapped frame, after the layer role exists.

wayland-client's `system` feature is required for wrapping a foreign
`wl_display`, but it introduces a native linker-order constraint.
`libgtk4-layer-shell` interposes Wayland symbols and must load before
`libwayland-client`. `build.rs` explicitly links gtk4-layer-shell so the ELF
`DT_NEEDED` order remains correct. A broken order produces regular detached
windows and warnings such as:

```text
Failed to initialize layer surface, GTK4 Layer Shell may have been linked after libwayland.
GtkWindow is not a layer surface.
```

Verify after dependency or build-system changes:

```sh
readelf -d target/debug/surfboard-plate \
  | rg 'NEEDED.*(gtk4-layer|wayland-client)'
```

`libgtk4-layer-shell` must appear first.

## Extending the shape

For another GTK surface:

1. Render it from `shape::append_path()` or move the geometry module into a
   shared library module if more than the plate needs it.
2. Build its GDK and compositor regions from `shape::region_spans()`.
3. Initialize layer-shell before mapping and attach `PlateMask` only after the
   surface is mapped. Rename/generalize `PlateMask` when it gains a second user.
4. Update regions only when integer dimensions change.
5. Test small dimensions, animated resizing, floating/docked placement, bright
   and dark backgrounds, blur disabled, and a compositor without either blur
   protocol.

For Qt/QML surfaces, reuse the geometry contract rather than the GTK wrapper.
Expose the same sampled polygon to `QRegion`, call `setMask()`, and use
`KWindowEffects` for blur/contrast, as the custom notification toast does.

Likely future shape consumers are the native tooltip and task-thumbnail popup.
Their window lifecycles and toolkits differ, so migrate them independently;
sharing a shape does not justify sharing surface-management code across GTK and
Qt.

The Settings UI exposes semantic geometry inputs rather than calculated surface
dimensions. `frontend/src/lib/dock-geometry.js` is the reactive boundary: icon
size, maximum zoom, padding, indicator offset, floating margin, and work-area
clearance feed it, while plate height, regions, offsets, popup shelves, and
anchors remain derived.

## Verification

The shape module tests assert center coverage, rejected extreme corners, full
row coverage, and valid clamping for tiny surfaces. Runtime acceptance should
also confirm:

- the plate and tooltips remain layer-shell surfaces
- all four blur corners follow the visible path
- the dual outlines remain intact during width breathing
- docked mode has unchanged top corners, square lower corners, side strokes to
  the screen edge, no lower outline, and no dark blur band near that edge
- changing the GTK theme cannot add a second radius to the client-color layer
- Floating ↔ Docked preserves the effective work-area and helper-surface shelf
- no layer-shell or "blur mask unavailable" warnings appear
- `qdbus6 org.kde.KWin /org/kde/KWin/Effects/BetterBlurDX surfaceShapes` lists
  `surfboard-plate alpha-threshold <fill opacity>`, and the dock log says
  `plate blur follows its own alpha`; no blur shows outside the plate's dark
  ring at any corner
- resizing does not introduce visible stalls or stale blur rectangles
