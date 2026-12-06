# Settings window shadow

Settings is a frameless toplevel (its own frame, squircle corners), so KWin
gives it no decoration and no decoration shadow. Since package release 170 it
asks KWin for the decoration's shadow itself, through KDE's shadow protocol
(`org_kde_kwin_shadow`, via KWindowSystem's `KWindowShadow`), the way Plasma's
panels and dialogs get theirs. KWin draws it like any window shadow: outside
the window, in window animations and effects.

## The recipe

The user's decoration is Sierra Breeze Enhanced, built from
`~/Desktop/KustomSierraBreezeEnhanced-V.2.1.0` (`kwinrc`
`[org.kde.kdecoration2] library=sierrabreezeenhanced`). Its `buildShadow`
(`breezedecoration.cpp`), Breeze's own:

- two box shadows of a rounded box, from a table per size: VeryLarge is the
  whole shadow 16 px down, a 64 px blur at 0.7 and a 32 px blur at 0.1 lifted
  8 px; Small is 4 px down, 16 px at 1 and 8 px at 0.4;
- blurred by Breeze's `BoxShadowRenderer` (Firefox's AlphaBoxBlur), black at
  the strength (`ShadowStrength`/255);
- the box sits 3 px inside the window (`Shadow_Overlap`);
- the window's shape is cut out of it (`DestinationOut`), and the texture is
  sliced about a 1 x 1 centre into eight tiles.

The user's settings (`sierrabreezeenhancedrc` `[Common]`): ShadowVeryLarge at
255 while active; `SpecificShadowsInactiveWindows=true` with
ShadowSmallInactiveWindows at 26 while inactive; the switch animates linearly
over `[Windeco] AnimationsDuration` (150 ms) in 12 frames, each frame's
parameters, colour and strength interpolated.

## Files

- `stacks/native/boxshadowrenderer.{h,cpp}`: Breeze's renderer, vendored
  unchanged but for its export macro (GPL-2.0-or-later, with its header; it
  is byte-identical in the decoration and upstream Breeze).
- `stacks/native/shadowrecipe.{h,cpp}`: the table, the settings
  (`readSettings`: the active decoration's rc, Sierra Breeze Enhanced's or
  else Breeze's, with the kcfg's defaults and bounds), the render with
  Settings' squircle cut out (lib/squircle.mjs's path in C++), laid out on
  the scale's device-pixel grid (`gridFor`, below), and the tile split.
- `stacks/native/windowshadow.{h,cpp}`: `WindowShadow`, the QML element.
  `target` (the window; not `window`, which in QML reads as the enclosing
  window's id), `radius`, `cornerK`, `enabled`. It keeps the active and
  inactive tiles and makes the transition frames as the switch reaches them.
  Each change is `destroy()`, new tiles, `create()`: both requests are pending
  until the window's next commit, so no frame goes without a shadow. A new
  scale (`DevicePixelRatioChange`, another screen) makes new tiles.
- `SettingsWindow.qml`: one `WindowShadow` on the backing window, off while
  maximized or fullscreen (square corners).
- `stacks/native/windowshadow_test.cpp` (ctest `windowshadow`): the settings
  from fixture configs, the texture's padding and cut-out, the tiles
  rebuilding the texture, the box-size claim below, and the grid: every
  offset a multiple of it in every switch frame, the profile unchanged.

## Differences from the decoration, and why

- **Box size.** The decoration sizes its box as 2 x smallSpacing x the blur
  radius (smallSpacing 3 for the user's title font): about 723 px, a texture
  about 850 px square, 2.9 MB per shadow, and 13 of them for the transition.
  Inside KWin that is cheap to keep; in Settings it is not. The box only has
  to be the blur's minimum (upstream Breeze uses exactly that), and large
  enough to hold the window's corners either side of the tiles' centre. The
  test renders the decoration's box beside ours: the same padding, and the
  same profile out from the window to within 1 of 255. A VeryLarge texture
  is now 361 px square (0.5 ms to render, the whole transition 2.5 ms); the
  two resting shadows cost about 2 MB (tiles plus the compositor's copy).
- **Shape.** The box's corner radius and the cut-out are Settings' (radius
  22, the plate's squircle k), not the decoration's rounded rect.
- **Scale.** Rendered 1 px per logical px, as the decoration renders its own:
  KWin takes a client tile's pixels as logical px (`Shadow::elementSize` is
  the image's size) and scales both alike.
- **Device-pixel grid.** KWin places each tile at its offset from the
  window and rounds it to device pixels. The decoration's padding is odd
  (VeryLarge: 87, 71, 87, 103), so at 1.5 every offset lands on half a
  device pixel and the whole shadow sits 0.5 px up and left of the window:
  a sliver of bare backdrop beside the left and top edges, the shadow half a
  pixel under the right and bottom ones. The decoration's own shadow does the
  same (measured below); the user's KDE Rounded Corners outer outline covers
  it on decorated windows, and Settings is excluded from that effect (its
  `surfboard` exclusion matches by substring). Settings' texture is laid out
  on a grid instead: `gridFor` the window's scale is the smallest number of
  logical px that is whole in device px (2 at 1.5, 4 at 1.25 and 1.75, 1 at
  whole scales, at most 20 at KWin's 5 % steps); the padding and the corner
  tiles' sizes are multiples of it. The texture gains a transparent margin,
  the box grows by whole pairs of px (the renderer centres odd and even boxes
  half a px apart, and its mirror assumes a square box) until the centre
  holds the box's centre, and the centre may be up to the grid wide where the
  window's span leaves no 1 px one (KWin stretches it along the edge either
  way). At grid 1 the texture is the decoration's, unchanged. VeryLarge at
  1.5: 365 px square, padding 88, 72, 88, 104, centre 182.

## Measured

Headless KWin at 1.5 (`~/dev/surfboard-grid-rig/shadowprobe`: run.sh,
session.sh, a disposable config with the user's decoration rc, window rules
for placement), with decorated windows beside Settings over a light
backdrop. Darkening against the backdrop at the same height, device px out
from the window:

| | 0 | 10 | 20 | 30 | 40 | 60 | 80 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| below, Settings active | 0.454 | 0.355 | 0.263 | 0.181 | 0.109 | 0.032 | 0.005 |
| below, decoration active | 0.447 | 0.350 | 0.250 | 0.171 | 0.106 | 0.032 | 0.005 |
| side, Settings active | 0.357 | 0.258 | 0.178 | 0.106 | 0.058 | 0.017 | 0.000 |
| side, decoration active | 0.355 | 0.259 | 0.177 | 0.105 | 0.059 | 0.014 | 0.000 |

Above (0 to 54 px) and inactive (below, 0 to 18 px) agree to 0.004. The
corners hug the squircle with no gap and nothing under the window.

These were at a whole logical position. The live window sat at x 513.0175
(device 769.53), and a thin bright line showed beside its left edge: the
grid above. Rig sweep (`session-sweep.sh`, Settings at 513.0175/84.219,
513.5/84.5, 513.34/84.67 and 513.67/84.34, light backdrop, Rounded Corners
off as live), luminance of the first device px outside the window against
the shadow beside it:

| | left | top | right | bottom |
| --- | --- | --- | --- | --- |
| odd padding (before) | 184.7 / 145.0 | 203.7 / 179.0 | 148.7 / 150.3 | 114.3 / 116.0 |
| on the grid | 158.0 / 145.7 | 187.0 / 180.0 | 161.0 / 149.7 | 131.7 / 115.3 |
| the decoration (active deco-b) | 171.7 / 139.3 | 195.3 / 171.3 | 142.7 / 144.3 | 110.3 / 111.7 |

The same at every position on the grid (it was position-dependent only with
Rounded Corners on, which the rig enables by default). What remains, about
17 % of the shadow's darkening in the last px on every side, is KWin's
bilinear sampling of a 1 px per logical px texture at 1.5: that px samples a
third of a texel into the cut-out. Only shadow under the window's edge would
remove it (a cut-out one px smaller), which darkens the translucent rim.

## Limits

- The settings are read when Settings opens: a change to the decoration's
  shadow shows from the next opening.
- Other decorations (Aurorae, Oxygen) get Breeze's recipe with `breezerc`'s
  settings.
- The rest of the edge's bilinear softening (above); the grid was judged
  live at 1.5 (package release 186) with no line left to see.
