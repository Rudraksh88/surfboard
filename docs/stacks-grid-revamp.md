# Grid visual revamp

Started 2026-09-26 from `ac23ba4`. The user supplied mockups (kept outside the
repository in the checkout's untracked `reference/`): the Grid on the desktop,
the header's left and right halves, search results in the header, and the
selected-file treatment, plus `Spinner.qml`, `MacWhiteLabel.qml` and a clear
icon. The [product contract](stacks-plan.md#product-contract) is unchanged: at
most 50 items with filtering before the cap, Escape clears the filter and then
dismisses, identity and request generations for asynchronous work, native menus
and drag-out, focus-loss and close-tile dismissal, the panel's reported zone,
and fade/teardown through `wp_alpha_modifier`.

## Target appearance

Measured from the desktop mockup, which is a 2880×1800 capture of the user's
1.5-scale output, so logical sizes are physical / 1.5:

| element | logical size |
|---|---|
| panel | about 1006 × 703, six columns |
| column / row pitch | about 161 / 218 |
| thumbnail highlight square | about 112 |
| selected label block | about 143 wide, four lines in about 71 |
| selected label fill | `#067CE2`, opaque |
| thumbnail highlight | a light lift of about +36…46/255 over the backdrop |

- **Panel**: the dock plate's glass with the plate's values for now (tunable in
  settings later), and the tooltip's arrow.
- **Header left**: folder name in `MacWhiteLabel`'s main variant, elided; a
  subtitle that cycles on tap ("Showing 50 of 9120 items", counts, total size)
  and reads "Search Results for '…'" while filtering, with the result count
  beside the title; the `Spinner` fades in while work is pending.
- **Header right**: a glass pill with Open in file manager and Search. Search
  morphs the pill into a field: the folder button splits off to the **left** as
  its own pill with springy, gooey physics, the icons blur and fade, and a clear
  button sits at the field's right end.
- **Scrolling**: content scrolls under the header, which has a progressive
  blur and fade from its bottom to the top, and a smaller one at the bottom edge
  while more content remains. Overscroll bounces at both ends.
- **Selection and hover**: a rounded rectangle behind the thumbnail with the
  subdued vibrancy; label rows on an accent fill that follows the text, with
  rounded concave shoulders. A shoulder appears whole or its rows merge, as in
  the user's Dolphin fork (`createConnectedTextPath` in
  `src/kitemviews/kitemlistwidget.cpp`).
- **Decisions (user, 2026-09-26)**: mockup size; folder pill splits to the
  left; Inter Variable for all Grid text. Grid thumbnails keep Fan's frame and
  drop shadow: the user first chose shadow without frame, then, seeing them in
  the Grid, kept both. The selection fill is the mockup blue for now: the
  KDE accent here is grey (104,107,111). An accent setting comes later.

## Blur

Coverage is `clamp(alpha / T, 0, 1)` with `T` published per window class by
`BlurShape`, and Fan and Grid share the class. The pill threshold (0.32) would
leave the Grid body's 0.30 plate fill at 94% blur, so the threshold follows
the view. Every Grid element sits inside the panel fill, so Grid content,
including thumbnail shadows, cannot shape the blur.

Content captures (`--capture`) unpremultiply the window, which clips the
superluminant pixels of the glass bands and the vibrancy effects. Use the
headless KWin rig for review captures that include them.

## Slices

Each slice stops for the user's review.

0. Documentation: this plan; PDF previews deprioritized.
1. Panel and window: plate glass with the tooltip arrow, window size and
   per-view blur threshold.
2. Cells: thumbnail squares, name/size/kind labels, selection and hover.
3. Header left: title, subtitle modes, spinner.
4. Header right: glass pill and search field, without the morph.
5. Split morph physics.
6. Scrolling: progressive blur/fade strips and overscroll bounce.

## Progress

### Slice 1: panel and window — 2026-09-26

- `surfaces/PlatePanel.qml` is a `TooltipSurface` (the tooltip helper's cairo
  painter) fed the plate's radius, fill and glass from `surfaces/PlateStyle.qml`
  and the tooltip's arrow height, half width, shoulder, tip and inset. The dock
  plate and the tooltip share the glass painter's band equations; the tooltip's
  version adds the arrow opening. `GlassSurface.qml` and `Geometry.js`, used only
  by the Grid, are removed.
- The host passes `surfaces.plate` as `SURFBOARD_STACK_PLATE` next to the tooltip
  JSON (`src/stacks.rs`); `launch.py` reads it from `config.json` when run alone.
  Like the tooltip settings, the resident helper keeps what it started with.
- Grid geometry follows the mockup: six 161×218 cells, 20 px sides, a 90 px
  header, body height at most 703. The window's rows are fixed at each opening's
  first selection, so filtering never resizes the surface. Narrow outputs drop
  columns.
- `BlurShape` publishes the plate fill alpha (0.30 by default) while the Grid
  shows and the pill fill alpha for Fan.
- Fix found in the first capture: the first selection's reveal measured the
  viewport before the window grew to Grid size and scrolled row one under the
  header. A fresh selection now starts at the top; only a retained selection is
  revealed.
- Interim: the old filter field and Open in Dolphin sit in the header's right
  half, and cells keep the old look at the new size, until slices 2–4.

**Arrow light (user report).** The first build showed a darker column above
the arrow, running into the arrow itself. The tooltip painter clears a column
of every light band above the pointer, as tall as the band is deep, then
repaints it with pointer contours faded out above the mouth. The dock tooltip's
6 px glow hides that; the plate's 26 px glow does not (offline: up to 8/255
darker with hard sides; `tooltipsurface-test` measures it). The dock tooltip
stays as it is (user). The Grid panel sets the stacks-only
`continuousArrowLight`: the deep glow runs straight across the mouth and each
column of the pointer continues the glow's brightest value just above it,
while the rim's contours follow the outline with the pointer shrinking with
depth, flattening where an inward offset of the flanks would close
(A·sin φ / (1 − sin φ), about 19 px here). The helper's extra tip pass is off
in this mode: with the rim already running round the tip it clipped to white.
Pills paint byte-identical pixels in either mode, and the panel's pixels away
from the pointer are unchanged; both are tested. Offline, the glow above the
mouth now equals the rest of the lower contour on every row down to the rim,
and the pointer's centre column rises without a dip into the tip. Headless
compositor captures on a flat backdrop (arrow centred and clamped near the
panel corner) and on the wallpaper show no column.

Validation: 167 Rust tests and the release build, native build, CTest 5/5, 29 Python tests (two opt-in skips), Fan
layout 5/5, `InteractionTest.qml` offscreen pass. Both hosted Wayland tests pass
inside a headless KWin (`Virtual-0` at 1.5, the user's copied config and blur
effect), so no window mapped on the user's session. A headless capture of
Downloads (read-only, scratch preview cache) shows the plate glass, the arrow
under `--pin-x 1300`, blur behind the panel and the published shape
`quickshell alpha-threshold 0.300008`. The user's live look is the acceptance.

### Slice 2: cells, labels and selection — 2026-09-26

- Cells follow the mockup: a 112 px square holding a 100 px `StackItem` (Fan's
  frame and drop shadow), then the label from 4 px below. Cell positions snap
  to the device grid, since 161 px columns fall on half pixels at 1.5.
- `surfaces/GridLabel.qml`: the filename on up to two lines, then size and
  kind. `LabelShape.wrapName` breaks after spaces or punctuation (the break
  points `KStringHandler::preProcessWrap` gives Dolphin), else at the last
  character that fits; the second line is middle-elided so the extension
  stays. Sizes use KDE's IEC units ("54.2 KiB"; Qt's "1 bytes" becomes
  "1 byte"); kinds come from shared-mime-info through the new
  `MimeIcons.description` ("JPEG image", "Zip archive", "Folder").
- Selection keeps the existing model (hover and keys move one current item).
  The thumbnail square gets `VibrantRect`: `vibrant.frag` outputs the
  premultiplied light MacWhiteLabel's subdued MultiEffect produces from a
  white fill (grey 15.4·a at alpha a), at a lift matched to the mockup
  (0.14), without a layer. The label rows sit on one `#067CE2` fill
  from `LabelShape.connectedPath`, a port of the Dolphin fork's
  `createConnectedTextPath`: rows padded 7/2 px, edges closer than two
  5 px radii snap to the wider row, the rest meet in concave shoulders. Both
  fade over 150 ms, as in the fork.
- Text is Inter Variable 13 px, weight 500, native rendering, 17 px rows.
  Names are white at 0.9 and size/kind at 0.6, flat approximations of
  MacWhiteLabel's main and subdued vibrancy over the Grid's dark glass.
  Values live in `surfaces/GridStyle.qml` for the settings stage.

Validation: native build (new shader), CTest 5/5 including a `mimeicons`
description case pinned to the C locale, `stacks/label-shape.test.cjs` 8/8
(wrapping, merging, a symmetric outline for the mockup's rows; added to
`check()` and `release-check.sh`), Fan layout 5/5, 29 Python tests (two
opt-in skips), `InteractionTest.qml` offscreen and both hosted tests in the
headless KWin. Headless captures of Downloads (read-only) and a disposable
fixture (a folder, a name without break points, a long kind, a 1-byte file)
show the square highlight, the shouldered label including the mockup's
narrow middle row, wrapping and elision. Not measured: opening latency with
the heavier cells (the scroll slice's performance check covers it). Live
hover and fade are the user's to judge.

### Slice 3: header left — 2026-09-26

- `GridHeader.qml` replaces the interim title. The user's `MacWhiteLabel.qml`
  and `Spinner.qml` now live in `surfaces/` unchanged. Measured from the
  desktop mockup at 1.5: the title in the main variant at 16 px with its
  baseline 39 px below the panel top, the subtitle in the subdued variant at
  14 px with its baseline at 63, both 30 px in; a 14 px spinner 13 px after
  the title, centred on its capitals.
- The spinner shows while the folder request is pending, while previews are
  still being generated, and during the filter debounce, after 150 ms so a
  warm opening does not flash it; it fades over 200 ms.
- Tapping the subtitle cycles "Showing 50 of 9120 items" (or "12 items"),
  "8950 files, 170 folders", "5.0 GiB in 8950 files" and the folder path with
  `~`. While filtering it reads "Search Results for ‘flash’" (or "No results
  for ‘flash’") with the match count beside the title, as in the mockup.
- User nits, fixed: the subtitle and count faded on every keystroke (each
  one dropped `ready` until its results arrived). A search now keeps its last
  answer while the next runs: the count stays, "No results" stays until
  results exist, and the subtitle crossfades only when its kind changes (a
  mode tap, entering or leaving a search, results versus none); query text
  and numbers update in place. And the mode now survives runs, not just
  openings: the shell keeps it in `$XDG_STATE_HOME/surfboard/stacks.json`
  through Quickshell's `FileView`/`JsonAdapter`. `launch.py` creates the
  directory and passes the file as `SURFBOARD_STACK_STATE`; without one
  nothing is read or written. The header only reports a tap (`modeChosen`).
- The adapter reports `directories` and `bytes` over every match alongside
  `matches`; without a query every entry is stat'ed already, so the totals
  cost nothing. `FolderSource` keeps them per request.

Validation: 30 Python tests (new totals case; two opt-in skips),
`InteractionTest.qml` offscreen with new header checks (every subtitle mode,
singular count, a first pending search without count or "no results", the
count and subtitle kind held while typing, "no results" held until results,
and the mode subtitle back when the search clears), node 13/13, CTest 5/5,
both hosted tests in the headless KWin. The keyboard lifecycle test now seeds
the state file with mode 2, checks the production Grid restores it, chooses 3
and the runner reads 3 back from disk. A probe with the same `FileView` setup
confirms a missing file loads defaults and is created on the first choice.
The headless rig now has its own `XDG_STATE_HOME`.
Headless captures of Downloads with a cold preview cache (spinner up while
previews generate) and a warm one (no spinner). The search look and tap
cycling are the user's to check live.

### Slice 4: header pill and search field — 2026-09-26

- `surfaces/GlassBlob.qml` + `glassblob.frag`: the dock tooltip's surface
  (Glass, or Dual when that is the tooltip style) on one or two capsules
  joined by a smooth union, so the pill can split. Per fragment it evaluates
  what the tooltip painter draws: the fill; each light band stroke by stroke
  as the painter rasterises it on its 1x map (strokes of step + 0.5 on the
  contours at innerEdge + i·step, composited over each other), with the
  vertical top/bottom mask and the bilinear scale-up, added without alpha;
  and the plus-darker ring with its side-to-centre gradient. Capsule
  contours at inset i are exactly the level sets of the capsule distance; the
  cubic corner handle k becomes a p-norm exponent (within 0.035 px of the
  painter's curve at radius 21). Rings use the difference of two edge
  coverages: `coverage(abs(d) - w/2)` had a kink at the ring centre that
  broke the slope estimate (up to 43 levels off on the capsule ends).
- `GlassBlobTest.qml` compares a GlassBlob capsule and split pair with
  TooltipSurface capsules at 1.5 on an opaque backdrop: with the user's glass
  settings mean 0.42 / max 12 levels, with the default Dual style mean 0.90 /
  max 9 (cairo's 16-bit colour rounding is a uniform ±1 over the fill). The
  comparison needs grid-exact sizes: at 101 px TooltipSurface squeezes its
  152 px texture into 151.5 device px, so the pill is 100 px (mockup 101).
- `HeaderActions.qml`: the 100 × 44 pill 25 px from the right and 23 px down,
  with folder and magnifier glyphs (`surfaces/HeaderGlyph.qml`, vectors sized
  to the mockup: 25 and 23 px, 1.5 px strokes) 29 px in from either end.
  Search splits it into a 44 px folder capsule and a 260 px field: at rest
  the folder capsule lies inside the pill, so the union is the pill; opening
  slides it out while the field widens, over 260 ms here (springs are slice
  5). The search glyph blurs and fades out as the field's magnifier, text and
  placeholder blur in; the clear button (the user's `clear.svg` path, drawn
  as a vector so no asset needs installing) appears with text.
- Behaviour: typing or Tab opens the field; Down, Tab or Backtab returns to
  the results, closing an empty field; Enter opens the selection; the clear
  button clears and keeps focus; Escape clears and closes the field, and with
  nothing to clear dismisses (the contract's two stages). The folder button
  opens the folder in the file manager as the old link did. A new opening
  resets the field without animating.

Validation: `InteractionTest.qml` offscreen with new checks (a new opening
starts closed, Tab opens the field, leaving an empty field closes it, typing
opens it with the text, a field with text stays open, Escape clears and
closes before dismissing, the folder and search buttons by pointer), both
hosted tests in the headless KWin, `GlassBlobTest.qml` in the headless KWin
with the default and the user's tooltip settings. A scratch preview (outside
the repository) renders both header states on the panel glass in the headless
KWin next to the mockup; a headless capture of the real Grid shows the pill in
place. The open/close motion and hover states are the user's to judge live.

### Slice 5: the gooey split — 2026-09-26

- `SplitMotion.js`: springs for the folder capsule (opening underdamped, about
  7% / 15 px overshoot; closing near-critically damped, since its glyph rides
  the capsule and would run into the search glyph), the field's left end
  (a small bounce either way), a liquid neck and a jelly wobble. A
  `FrameAnimation` steps it in fixed 1/240 s substeps (stalls clamped to
  50 ms) while anything moves, then settles exactly on whole pixels.
  Reversible mid-flight.
- The neck: the two capsules only ever form a plain union (a smooth union
  bulges where their top and bottom edges coincide while they overlap). A
  neck bar from the folder's left cap centre to the field's left cap centre
  joins them. While they overlap it is full height with no smoothing, so the
  union is their crease-free outline and the pill stretches like liquid. As
  they part it thins to a waist, smooth-unioned into each capsule with a
  fillet that grows as it thins, stretches with the folder's overshoot and
  pinches off (about 0.26 s in); the stubs retract and the snap kicks the
  wobble. Closing, the neck reaches out as the gap closes and the pieces
  merge back into the pill. At rest there is no neck either way.
- The folder capsule stretches along its flight (up to 16%, from its speed)
  only once it has left the pill: a squashed capsule inside the pill left a
  step in the outline. Its glyph squashes with it.
- Shader: `glassblob.frag` takes the neck pieces and unions them into the
  capsules, smoothly with `blend` or plainly without. The first cut skipped
  the neck whenever `blend` was 0, which was exactly the overlap phase.
- Fixes found on the way: GlassBlob and VibrantRect import the native module
  themselves (its library carries their shaders), and the initial motion
  state is created on completion, removing a binding loop on `shape`.

Validation: `stacks/split-motion.test.cjs` 6/6 (exact resting shapes with no
neck, bounded overshoot, exactly one snap with a neck before it and none
after, merge neck on closing, mid-flight reversal, 60 against 240 Hz within
1 px, finite shapes through stalls and repeated toggles; in `check()` and
`release-check.sh`). `InteractionTest.qml` offscreen now also opens the field
and checks the frame clock settles it on the exact open shape.
`GlassBlobTest.qml` is unchanged at rest (user glass mean 0.42, Dual 0.90);
both hosted tests pass in the headless KWin; Python 30 (two opt-in skips);
CTest 5/5. Motion was reviewed on 60 Hz filmstrips of the real HeaderActions
stepped through the same physics in the headless KWin, opening and closing:
creases while overlapping, a hump from a large fillet, a ledge from the
squash and the skipped neck were each found there and fixed. Live feel,
timing and the wobble strength are the user's to judge; the constants sit at
the top of `SplitMotion.js`.

**User nits, fixed before commit.** (1) Frame by frame, the bridge snapped
while still a few pixels thick, and its stubs appeared at once. The neck is
now two tapered halves (exact uneven-capsule distance in the shader, checked
against brute force), thick at the capsules and thinner at the waist. Opening
thins the waist to a hair before it parts (0.16 px at the break in a 60 Hz
trace, from 15 px over nine frames), then each half retracts as a point into
its capsule, starting and ending just inside it so nothing pops. Closing, the
points reach out from both capsules, touch (0.8 px apart) and only then
thicken; the last of the crease fills over several frames as the capsules
overlap. A started pinch runs to the break even if the folder's bounce
narrows the gap again. (2) Typing and pressing Escape rebuilt every cell:
each refresh cleared the list, so all 50 delegates were destroyed and
recreated even for the same files, and the grid blanked meanwhile.
`FolderSource.incremental` (the Grid only; Fan reads rows by index once per
slot) keeps the rows until the replacement selection arrives and updates them
in place, keeping delegates for files that stay. Applying the unchanged
selection after type-and-Escape now takes 1 ms instead of about 45 ms.

Validation added: `split-motion.test.cjs` 8/8 (the bridge parts only below
0.6 px and never returns, the neck only appears or vanishes collapsed or
hair-thin, the halves never jump, closing joins only with the tips within
1.5 px); `SourceTest.qml` now checks in-place updates keep every delegate
object for an unchanged selection, keep and move survivors and create only
new ones for a reordered subset, and keep or drop previews by file
signature. A scratch probe in the headless KWin (production shell on
Downloads, "a" then Escape 80 ms later) logged the old clear-and-rebuild
stalling the UI thread 45–109 ms at the rebuild in every run; with in-place
updates that stall is gone. Both variants also showed occasional ~117 ms
UI-thread stalls, which a control run reproduced with no typing, no refresh
and no blur layers, so they belong to the headless compositor's pacing, not
to this path; the user's live check is the acceptance.

**Second nit round.** (1) The Grid's pointer now follows the folder tile's
live magnified centre, as menus and the thumbnail popup do; the panel keeps
its resting anchor. The dock sends `stackanchor` (folder id, quarter-pixel
steps, deduped in `stack-control.js`) from the same pass that moves the menu
and popup arrows, and once as the open request goes out; the host forwards it
to the helper as `{"op":"anchor"}` only while that folder is open and not
closing; the helper applies it to the current token (or holds it for an
opening waiting on the old surface), and each opening starts at rest. Fan
ignores it. Redrawing the whole 1006x711 panel per pointer step would cost
8.7 ms at 1.5 (13.8 worst), so the painter renders row bands (its light maps
sized to the band) and `TooltipSurface` splits a continuous-arrow surface into
a body texture, rendered once per size or style, and a pointer band of about
42 px redrawn alone: 1.06 ms (1.52 worst) per step. Accepted live.

Validation added: CTest `tooltipsurface` 12 (bands stitch into the full
surface within one level; rows above the pointer band are identical for
pointer offsets -90 and 80); cargo (`Requests::arrow` only for the open,
non-closing folder; `stackanchor` parse); frontend 160 (anchor dedupe,
replacement, reopening); `ShellKeyboardTest.qml` (an anchor moves only the
pointer, stale tokens and a closing Grid are ignored, a new opening points at
rest) through both hosted tests in the headless KWin. There, a hosted Grid on
Downloads with anchors at rest, +60, -150 and beyond its corner (clamped) and
a 120 Hz sweep kept the panel still and showed no seam at the band split.
