# Adaptive dots (2026-11-07)

The running dots and the separator are vibrant light: premultiplied grey
added to the backdrop ([dock-icon-glass.md](dock-icon-glass.md), "Vibrant
dots and separator"). Over a light backdrop added light has nowhere to go:
in the rig, over a light wallpaper the plate reads luma 0.725 and every dot,
active or not, clips to white (1.0): low contrast, and the active dot no
longer stands out. Now, over light backdrops, the dots and separator turn
**plus-darker**, as macOS's do: the active dot solid black (0.000), the
inactive dots 0.490, each mark deciding for itself at its own x.

User decisions (2026-11-07): the compositor reads the backdrop (Better Blur
DX fork), not screenshots; per mark, not the whole dock; dots and separator
(the active dot's glow fades out while dark); plus-darker; no frame drops,
performance as it was.

## How the dock learns the backdrop

A client cannot read the pixels behind it. Better Blur DX already has them,
blurred, every time it re-blurs the dock window, so the fork gained a
**backdrop probe** (fork branch `surface-probe`; contract in the fork's
`docs/surfboard-integration.md`, "Backdrop probes", capability
`surface-probe`):

- The dock registers a strip of its window: the dot row (`indicatorSize`
  tall, `indicator_offset` above the bottom fill), the window's full width,
  in 8 px bins (`BackdropProbe` in `shell.qml`, native
  `stacks/native/backdropprobe.{h,cpp}`). The strip never moves with the
  row's width or the zoom: bins off the window's blur region read -1.
- The probe samples the dock window's blurred backdrop, which is the plate
  surface and whatever is behind it: the background the dots actually sit
  on, blur and all.
- Only frames that re-blur the dock (the effect's blur cache flushes) are
  sampled, at most every 33 ms, with one readback in flight; the result
  goes out as a D-Bus signal only when a bin moves by more than 1.5 / 255,
  at most every 50 ms. A re-blur skipped by those limits is not lost: if
  nothing re-blurs within the interval, the effect re-blurs the dock once
  more, so a single-frame change (a window closing behind the dock) is read.
- Nothing waits: the strip is scaled into a tiny framebuffer and read into
  a pixel buffer inside the frame; the fence is made after KWin has
  submitted the frame and polled with a zero timeout.

On the dock side nothing runs per frame either: `BackdropMark` (one per dot
and per separator) reads `lumaAt` its own centre x only when a reading
arrives or the mark appears, and crossfades over 200 ms when it flips. It
keeps the backdrop (the dark look's alpha) only while the mark is dark and
only when it moves by more than 0.005 (`nextBackdrop`; under one 8-bit
level of the dark dots down to 0.44), and only the active switch eases the
dark dot's alpha. So a reading redraws nothing unless a mark flips, or a
dark mark's backdrop moves visibly: light marks, most of the time, cost
the dock nothing.

## Light or dark

`lib/vibrancy.mjs` (tested in `stacks/dock-vibrancy.test.mjs`):

- **When.** A mark goes dark from luma 0.56 and light again below 0.44. At
  0.5 the active dot's light and dark marks are equally strong; the gap
  keeps a mark near the line from flickering. No reading (the effect lacks
  the capability, icon glass off): light, as before.
- **How dark.** Plus-darker takes an amount of light from the backdrop;
  source-over can only scale it. Black at `amount / backdrop`, with the
  probe's reading as the backdrop, removes exactly `amount` there, and is
  solid black where the backdrop is darker than the amount (plus-darker
  clamps at black). The separator mirrors its light lift (0.157). The dots
  do not (user, 2026-11-07: mirrored, the dark active and inactive dots
  looked too alike): the active dot is solid black over any light backdrop,
  the others take 0.26 (their light lift is 0.321), a touch more
  transparent (`darkDotAlpha`). The active/inactive change animates the
  alpha as it does the lift. `vibrant.frag` mixes the two looks by `darkness`; at 0 its
  output is unchanged, so the Grid's uses of `VibrantRect` are untouched.
- **Glow.** The active dot's glow adds light, which shows nothing on a
  light backdrop; it fades out with the dot's darkness.

## Measured (rig, 2026-11-07)

Headless KWin on the dev machine's GPU (AMD Radeon 880M, radeonsi, GLES
3.2), the fork build in `iconglass/plugins-probe`, the real dock
(`drive.py`, steps `rest`, `sweep`, `backdrop`):

- Light wallpaper, plate 0.725: dots 1.0 / 1.0 (inactive / active) with the
  old effect; 0.426 / 0.047 with mirrored amounts (`dots-light1`); 0.490 /
  0.000 now (`dots-light2`).
- Falls wallpaper: the dock region is pixel-identical to the old effect
  (max difference 0, `dots-falls-old` vs `dots-falls1`).
- Half light, half Falls: marks over the light half dark, the separator
  over the Falls half light (`dots-split1`).
- Wallpaper swapped in one frame, Falls → light → Falls: dots follow both
  ways, and the end state is pixel-identical to the start (`dots-swap1`).
- Cost, two zoom sweeps across the row (`dots-sweep2`): at most 30
  captures and 15 signals a second; inside KWin's frame a capture costs
  29 µs CPU (median; p90 40), the fence 7 µs and the readback 14 µs after
  it. Nothing when nothing behind the dock changes. The first version made
  its fence inside the frame: Mesa then flushed KWin's command stream
  early, 143 µs a capture; moving the fence after the frame removed it.
- Dock redraws (Quickshell `QSG_RENDER_TIMING`, frames per burst, release
  120): a dark-to-dark wallpaper swap (no flips) 0 frames, as without the
  probe (the first version: 23–24 frames over 0.4 s a swap, every reading
  restarting a 220 ms alpha animation on every dot, light ones included);
  a light/dark flip 15–16 frames over 0.23–0.31 s, the crossfade (was ~30
  over 0.55 s); a hover's zoom 36 frames, 35 without the probe (was 55).
- Probe accuracy against the screenshot with nothing on top (thumbnail
  popup rig, `probe1`/`probe2`): bins match the shot's luma within the
  blur's smoothing, white window edges in the right bins, and the strip
  is the right way up.

## Tooltip text (releases 121–122)

The dock icon tooltip's label (`surfboard-tooltip`, plain white at 0.85)
turns opaque black over light backdrops, with a 150 ms colour transition.
User decision: the tooltip's own probe, not the dots' reading at its x. The
dots' guess fails in "always visible" mode, where maximized windows end at
the plate: the dots see wallpaper while the tooltip sits over the window.

- The tooltip helper registers a probe on its own class
  (`src/bin/surfboard_tooltip/backdrop.rs`): a strip one text line tall
  from the top padding, 2048 px wide in 16 px bins (bins past the window
  read -1; the mean of the rest is the reading), again after an effect
  reset and when the padding changes. It needs no host relay: the helper
  has its own geometry and fill.
- The tooltip stacks below the plate and the dock window (same Top layer,
  mapped first), so its blurred backdrop is only what is behind it; a
  strip on the dock window's band would have read the tooltip itself.
- The text sits on the tooltip's fill over that backdrop
  (`under_text`: backdrop · (1 − a) + fill · a); dark from 0.62, light
  again below 0.50, a little later than the dots' 0.56 / 0.44 (user,
  release 122: at the dots' thresholds it turned black over light-grey
  UI). With the default fill (#323232 at 0.32) that is a backdrop of about
  0.82 to go dark (was 0.73) and 0.64 to go light again (was 0.55). Black
  went from 0.85 to opaque (user): partial alpha only lets the backdrop
  through the glyphs.
- Cost: nothing while no tooltip shows (an invisible tooltip is not
  blurred). While hovering, captures ride the tooltip's own re-blurs: rig,
  16 hovered icons, 288 captures (about 18 a second, under the 30 cap) at
  the dots' ~29 µs each and 24 signals. A change reaches the signal in
  8–77 ms (the 50 ms signal limit included), so a flip lands inside the
  220 ms fade-in.
- Rig: over the light wallpaper the tooltip body reads 0.713 and the text
  went from at most 0.957 (white) to 0.106, then 0.000 opaque
  (`tip-light2`); over a #c8c8c8 wallpaper (body 0.596) it now stays white
  (`tip-mid2`); over Falls the tooltip and dock are pixel-identical to the
  effect without the probe (`tip-light-old`, `tip-light1`,
  `tip-falls-old`, `tip-falls1`).

## Limits

- The separator reads the dot row's strip at its own x, not its own
  height; the blurred backdrop changes slowly upwards.
- A dragged separator (`DragFollower`) stays light: it can be anywhere.
- No reading while the dock window has no blur region (icon glass off,
  `SURFBOARD_DOCK_ICON_GLASS=0`, the row during a drag's lift shadow, the
  dock hidden): marks keep their last state.
- Luma is of the encoded values, as the compositor blends them; on an HDR
  or wide-gamut output the effect's offscreen format may differ (the probe
  logs the format once; RGBA8 on the dev machine).
- Needs the fork with `surface-probe` (and `surface-key-dock`); without it
  the dots and the tooltip text stay as they were.
- A tooltip that shows over a backdrop unlike the last one's can fade in
  with the last text colour for its first frames, then cross to the right
  one within the fade-in.
