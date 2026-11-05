# Dock icon glass (release 105, 2026-11-05)

Translucent dock icons frost what is behind them, as in the macOS dock: the
MacTahoe Trash's 0.63-alpha body and the stack's close arrow (white fill
fading from 0.40 to 0.14 alpha) show a blurred backdrop rather than the
sharp wallpaper and plate edge. Opaque icons look the same as before.

## How

- The QML dock window (`stacks/ui/dock/shell.qml`) requests a blur region:
  the row's input width plus 8 px each side for badges (the whole window
  while dragging), at the window's full height for zoom and bounce. It is
  cleared while the dock is hidden. Only the region's bounding box is
  blurred.
- Better Blur DX's alpha pass shapes that blur by the window's own alpha. The
  dock publishes kind `alpha-threshold` at T = 0.12 (`BlurShape`,
  `stacks/native/blurshape.cpp`). That gives full blur under the faintest
  glass we ship (the close arrow's 0.14), with room for 8-bit rounding and
  resampled edges. The antialiased rim gets the client's own coverage,
  composited as `(f − a) / (1 − a)` (fork `docs/surfboard-integration.md`,
  "Exact rim coverage").
- **Key.** The dock and the stacks are both `quickshell` processes, and KWin
  names a layer surface after its executable. They need different
  thresholds (stacks: their fill alpha, 0.30–0.32). The fork therefore
  looks up `<class>@dock` first for dock-type windows (capability
  `surface-key-dock`), and the dock publishes `quickshell@dock`. The stacks
  keep publishing `quickshell`.
- **Fallback.** Without `surface-key-dock` (or `alpha-threshold` or
  `alpha-mask-enabled`) the dock publishes nothing and requests no blur.
  Otherwise the window would inherit the stacks' shape, or silhouette mode,
  which blurs soft pixels out to their 0.02 contour. The Quickshell log says
  which: `Dock icon glass: published …` or `… effect lacks …`.
- **Drags.** While a drag's lift shadow shows (from the lift to the end
  of its 340 ms landing fade; `DragFollower.shadowShown`), the dock
  requests no blur. By alpha alone the shadow (black, up to 0.5, σ 9) reads
  as glass and frosted the backdrop around the dragged icon. Blur is
  requested per window, so every glass icon in the row goes clear for the
  drag and comes back once the shadow has faded.
- `SURFBOARD_DOCK_ICON_GLASS=0` switches it off (rig A/B).

## Evidence (headless rig, 2026-11-04/05)

Rig: `~/dev/surfboard-grid-rig/iconglass/` (a copy of the parity rig, with
the snapshot's Trash pin pointed at MacTahoe `user-trash.svg`; `PLUGINS=`
selects an effect build, `ICON_T=` holds `quickshell` at a threshold by
hand). Steps rest, stare, stack, dragout over the Falls wallpaper; runs
`falls-off2`, `falls-t12`, `falls-t32`, `dockkey-new`, `dockkey-oldfx`.

- **No leak.** Pixels the dock leaves untouched get no blur: 0 pixels over
  2 levels against the glass-off run, in every state (rest, every stare,
  stack open, drag).
- **Own key.** With the new effect and no hand publishing, the dock's
  pixels match the hand-held T 0.12 run within 1 level, with a stack open
  too (the Grid published `quickshell` at 0.30 meanwhile). The stacks'
  1.54 M pixels match the old effect's within 1 level.
- **Old effect.** The dock is pixel-identical to the glass-off run.
- **Memory.** No change: 186 vs 184 MiB PSS for the dock's process, glass
  off vs on (both with the same rig publish loop; that loop itself inflated
  PSS, so earlier runs without it are not comparable).
- **GPU cost: not measured.** KWin's DRM fdinfo is unreadable (the process
  is not dumpable), in the rig too.

## Known effects (accepted 2026-11-05)

- **Soft pixels get blur too**, scaled by alpha / T: baked icon shadows
  (the user's Photos, Screenshot and folder icons), the active dot's glow,
  badge shadows. Over the plate a second blur barely shows. Above it, the
  drag lift shadow did the worst of it (a frosted halo around a dragged
  icon), so glass is now off during a drag (user, 2026-11-05, after seeing
  it live). In the rig, `drag-mid` and `dragout-lifted` are pixel-identical
  to glass off, and the glass is back after the drop and after the spring
  home (runs `liftoff-on`, `liftoff-off`).
- **Glass over the plate is more saturated**, because the effect's
  saturation boost runs again on the already boosted plate (close arrow
  red channel 148 → 167 at T 0.12). Kept; judge live.

## The active dot's glow (release 106, 2026-11-05, user-verified)

The glow (a white box-shadow around the active dot) had two problems once
the glass was on:

- **Blur.** Its soft white pixels carry alpha, so they got the glass blur
  too, and around the dot the plate's bottom highlight line was frosted
  away. It now adds light instead of painting over: premultiplied colour
  at alpha 0 (plus-lighter), the superluminant-pixel trick the plate's
  Glass outline already relies on. KWin adds it to the backdrop, and the
  alpha mask never sees it. In the rig, glass on vs off around the glow
  differs by 0 pixels (1,524 before).
- **Star.** Qt's `RectangularShadow` approximation was 15–25 % brighter
  along the axes than on the diagonals at this blur-to-size ratio: a
  streak through the dot. `DockGlow.qml` + `dockglow.frag` integrate the
  exact disk-blurred-by-a-Gaussian per device pixel (16 strips, erf;
  within 1e-5 of brute-force convolution, the same at every angle).

Size and strength follow the accepted look, not the CSS: the old
`blur: 16` measured as a Gaussian of sigma 6 over the dot's radius plus
the spread (7 logical px) at 1.07× (rms 0.0045 of coverage), so the glow
uses blur 12. Strength 0.45 matches the old over-blend (white at 0.6) over
a plate 30 % bright. Old and new are within 2–6 levels at every radius in
the rig, with the axis streak gone. Additive light keeps the backdrop's hue
where the over-blend pulled it toward white, so on a strongly coloured
plate the glow reads a little warmer.

## Vibrant dots and separator (release 107, 2026-11-05, user-verified)

The running dots and the separator line use the Grid's subdued vibrancy
(the secondary text's recipe, `vibrant.frag`): premultiplied grey light at
alpha light / 15.4, added to the backdrop instead of white painted over it,
so they take on the plate's hue. Each keeps its old brightness over a plate
30 % bright, the glow's reference (`lib/vibrancy.mjs`, tested): white at
0.22 (separator) → lift 0.157, 0.45 (other running apps) → 0.321, solid
(the active app) → 0.714. The active/inactive change animates the lift.

`VibrantRect` moved from `stacks/ui/surfaces` into the native module:
Quickshell loads no QML from outside a shell's own directory (an import of
`../surfaces` from the dock resolves to `qrc:/qs-blackhole`), and the
native module is the one both shells import.

Rig, Falls plate: dot luminance 137 → 139 and separator 109 → 107, with
the plate's orange showing (green unchanged, red up, blue down); the active
dot stays white. The recipe's small alpha gets a sliver of glass blur: at
most 3 levels on the dots and separator (7 on the active dot's edge).
Kept on purpose (user, live): the blur's contrast and saturation make the
dots and line richer. A dragged separator now casts almost no lift shadow,
which is drawn from alpha.

## Open

- Live (user, 2026-11-05): the glass and the drag trade-off are accepted;
  other icons are almost always opaque, so the row going clear during a
  drag is rarely visible.
- Shadows can't be told from glass by alpha, but they can by colour: the
  lift shadow, badge shadows and 98–99 % of the soft pixels in the user's
  baked icon shadows are pure black (premultiplied rgb 0 at any alpha). A
  black key in the fork (the parked `no-blur-shadow` flag, 825547d, plus
  subtracting the local shadow alpha on mixed edge pixels) would keep the
  glass during drags and also clear baked icon shadows. Not pursued.
- GPU cost while magnifying (the region is taller than the plate's).
