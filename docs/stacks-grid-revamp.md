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

Status: done on 2026-09-27 (`c50e73a`, package release 26; the header pill's
backdrop blur followed in release 29). All six slices, their nit rounds, a
cosmetic pass, click to select and the Grid messages landed; the
[Progress](#progress) log records each. Remaining Grid work (glass,
accent and `GridStyle` settings) belongs to the settings stage in the plan's
[current state](stacks-plan.md#current-state--2026-09-27).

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

(2) Tried and rejected live: concave fillets at the bridge's junctions sized
from each corner's depth (so they flatten as the blobs fuse), the two neck
halves smooth-unioned at the waist, and round bead tips while apart. Tests and
headless filmstrips looked right, but live the split looked worse than the
slice 5 motion, which stays as shipped. Useful if this is revisited: a smooth
union of radius k lifts an edge lying within k of the other shape, so a
junction fillet larger than the corner depth raises the pill's top edge (a 2x
fillet measured 0.7 px).

Validation added: CTest `tooltipsurface` 12 (bands stitch into the full
surface within one level; rows above the pointer band are identical for
pointer offsets -90 and 80); cargo (`Requests::arrow` only for the open,
non-closing folder; `stackanchor` parse); frontend 160 (anchor dedupe,
replacement, reopening); `ShellKeyboardTest.qml` (an anchor moves only the
pointer, stale tokens and a closing Grid are ignored, a new opening points at
rest) through both hosted tests in the headless KWin. There, a hosted Grid on
Downloads with anchors at rest, +60, -150 and beyond its corner (clamped) and
a 120 Hz sweep kept the panel still and showed no seam at the band split.

**Third round: the split reworked.** Comparing both live, the user found the
rejected version cleaner (no hair-thin thread) but late, with no time to thin
before snapping, and the slice 5 one hair-thin for too long, its dark ring
reading as a black thread; closing, a frame or two still met blob to blob
with no concave junction. Offline filmstrips (a JS copy of the shader's
distance field, stepped at 60 Hz) showed why: slice 5 approached the break
exponentially (five 60 Hz frames under 1.2 px), the rejected fillets met in
an X that held five frames and then parted into points, and both left V
creases at the waist and, closing, V notches where the caps' circles crossed
while the neck lagged.

The neck halves are gone. A liquid bridge joins the facing caps: the region
between them bounded by arcs of a fillet circle tangent to both, so every
junction is concave and tangent, the waist (the arcs' lowest point) is round,
and nothing can rise above the capsules. One signed waist drives it; below
zero the arcs cut the centre line and leave two stubs, their ends rounded by a
smooth intersection of the upper and lower arcs, that recede as it falls.
Joined, the fillet radius is fixed (14 px), so the bridge thins as the
capsules part and flattens into the pill as they fuse (flat by 20 px of
overlap); overlapping caps always keep a fillet. Opening, past a 9 px gap the
waist pinches on a clock, 0.1 s to the break along a curve that narrows ever
faster (waist ~ progress^0.4), so at 60 Hz it reads 10.5, 8.0, 5.6, 3.8, 2.5,
1.4, parted, breaking at 0.30 s instead of 0.38 s, and is under 1 px for about
3 ms at any refresh rate; the stubs recede over 70 ms. Closing, the stubs
reach out, touch and the bridge widens steadily (a critically damped merge;
the fast curve would pop 4 px in a step there). The shader fades the dark
ring where the bridge is under 3 px thick, so the last frame before the break
(or the first after joining) is a hair of glass, not a black thread. The
spring motion (overshoot, wobble, stretch) is unchanged.

Validation: `split-motion.test.cjs` rewritten, 11/11 (resting shapes; one
snap between 0.15 and 0.4 s; reversals; 60 against 240 Hz; finite shapes;
the waist never steps 3 px or more, thins from 8 px for over 60 ms and is
hair-thin for at most one 240 Hz step, the stubs round at once; closing joins
without a jump; overlapping caps always have a fillet radius over 8 px; a JS
copy of the shader's distance field shows no rise above the capsules; the
fillet circle touches both caps and the drawn waist is where the shapes say).
Real-shader filmstrips in the headless KWin match the offline ones.
`GlassBlobTest` unchanged (user glass mean 0.42, Dual 0.90); InteractionTest
and both hosted tests pass (one InteractionTest run failed its first key
click before the window was active, and passed on rerun); CTest 5/5. Feel
and timing are the user's to judge live; the constants sit at the top of
`SplitMotion.js`.

**Fourth round: the metaball melt.** Live, everything but the stubs was
accepted; they kept a one- or two-pixel pointed join. The user's reference
(a metaball merge and split GIF) showed the target: before touching and
after parting, each blob's facing side swells into a convex, lemon-like tip
that blunts within a couple of frames, and the caps flow into the bridge with
no seam. The arcs cannot do that: past the break they leave concave horns,
and a circle meeting a tangent arc jumps in curvature. So near the break the
bridge now melts into a field blend of the two capsules, a C2 (cubic) smooth
union computed on the capsules shrunk by 3 px and grown back (the capsules
stay exact; anything the blend adds is rounded to at least 3 px, so a small
bulge swells instead of pointing). Below a 4 px waist the outline fades from
the arcs to the blend, whose radius is solved to give the same waist, so the
two agree throughout; parted (and, closing, before the touch) the blend alone
shapes the caps, its radius falling from touching to the gap's width. A
smooth union lifts where two edges run close, here the shoulders around the
break, so the shader clips the blend to the pill's own top and bottom lines;
a first attempt that capped its radius instead parted the blend before the
arcs and pushed out spikes for three 144 Hz frames. Offline silhouettes
looked right but the real shader still showed a pixel nub at every tip:
the ring fade, meant for thin necks, also removed the dark outline at the
tips (they sit on the centre line) but not on their flanks, so each tip
seemed to poke out past its outline. The fade now applies only where the
edge runs along the neck (from the outline's slope), never across a tip.
Filmstrips on a mid-grey background then showed a wider dark ring on the
facing sides while they swell: the blend compresses its distances there (the
capsules pull against each other), and the ring and light bands are drawn a
fixed distance wide. While melting, the shader rescales the blended distance
by its gradient, so they keep their true widths.

Validation: `split-motion.test.cjs` 12/12, now on the drawn outline (a JS
copy of the shader's distance field, arcs plus melt): 60 Hz opening reads
12.7, 10.5, 8.0, 5.6, 3.8, 2.5, 1.4, parted; hair-thin for at most one 240 Hz
step; no rise above the capsules; and the parted tips' radius of curvature
is over 8 px from one 240 Hz step after the break or before the touch
(measured 14 to 40 px). Real-shader filmstrips at 60 and 144 Hz in the
headless KWin: one lemon-tip frame at the split and the touch, round
swellings otherwise, no nub. GlassBlobTest unchanged (0.42 / 0.90);
InteractionTest and both hosted tests pass; CTest 5/5.

**Fifth round: the goo filter's timing.** Live, the melt had no sharp joins,
but the snap felt a little abrupt. Measured against the user's reference GIF,
the reference is a goo filter (blur and threshold) with a constant reach: at
its first four parted frames a Gaussian of constant width (about 0.34 of the
small blob's radius r) reproduces the tips' profiles, and so does a quadratic
smooth minimum of constant radius (about 0.92 r, within 0.01 r at 10, 20 and
30 px from the tip); the cubic one is blunter at the first frame. Its waist
narrows as the square root of the time left (about 0.95 px per √ms at our
size over the last 150 ms), and after the break each tip recedes on an
exponential (halving every 40 ms or so): pointed for a frame at 25 fps, blunt
by about 110 ms. Here, 4 ms after the break the tips already had a 13.7 px
radius of curvature and 18.5 px at 8 ms (the caps' is 22), so the lemon lasted
less than a 144 Hz frame and the X became two round swellings at once. And the
"3 px rounding" of the fourth round did nothing: a polynomial smooth minimum
depends only on a − b, so smin(a + R, b + R) − R = smin(a, b).

- The field blend is the quadratic smooth minimum, and the arcs melt into it
  from an 11 px waist down to 4 px (was below 4 px), so the round waist
  narrows into the X over about five 60 Hz frames.
- The pinch runs from the waist it had when it began, at
  36 px · √(time left): 12.7, 10.8, 9.8, 8.6, 7.3, 5.6, 3.1, parted at 60 Hz
  (the break at 0.29 s as before). A first cut applied the square root to the
  joined waist, which shrinks as the capsules part; that held the neck near
  2 px for 40 ms at 144 Hz.
- Parted, each facing side reaches half the gap times an exponential ease-out
  (time constant 65 ms, gone at 260 ms), and the blend's radius is solved from
  that reach exactly: along the centre line the capsule distances run
  straight, so it is gap + 2√(reach · (gap − reach)). Closing, the facing
  sides swell the same way before they touch. At 144 Hz the tip radius is
  2 px at the break, 5 px at +8 ms, 15 px at +42 ms and the cap's own by
  +90 ms; the reach falls from 8.9 px to 4.2 at +42 ms and 1.0 at +108 ms.
  The break happens at a gap of 0.84 r (the reference's is 0.49 r), which the
  unchanged folder flight sets, so the lemons are longer than the
  reference's.
- Real-shader filmstrips then showed the dark rings of the X's arms knotting
  at the crossing for a frame, since the ring fade was weighted by the edge's
  direction (to keep it on parted tips) and the arms run diagonally. Joined,
  there are no tips, so the ring now fades by the neck's thickness alone,
  from 4 px (was 3).

Validation: `split-motion.test.cjs` 12/12, with the pinch checked against the
square-root law over its last 60 ms (hair-thin for at most one 240 Hz step)
and a new check that parted swellings are convex everywhere, recede
monotonically in steps under 1 px, blunt monotonically while visible, are
pointed at first (tip radius under 8 px) and are gone after 0.15 to 0.3 s.
Silhouette sheets aligned on the break against the reference frames, and
real-shader filmstrips at 60 and 144 Hz in the headless KWin on a mid-grey
background. `GlassBlobTest` unchanged (0.42 / 0.90); InteractionTest passes in
both variants (whichever runs first in a fresh headless KWin can miss its
first key click, as before); both hosted tests; `release-check.sh` green.

**Ring nit.** Frame by frame, the dark ring along the neck changed strength
in a hard step where the bridge met each cap (and less so while joining). It
was not the thin-neck fade (which is inactive at those waists) but the ring's
side-to-centre gradient: the shader took it from a rectangle interpolated
between the 44 px folder and the 260 px field, so leaving the folder's side
put a point in the middle of a much wider rectangle within a pixel (0.50 to
0.22 opacity between adjacent pixels in a trace along the ring). The ring
now mixes the two capsules' own gradients by the same weight, so it is exact
on either capsule, and eases to the centre strength towards the middle of a
bridge, only where the bridge adds to the capsules. Along the ring the
largest step between adjacent pixels is now 0.05 opening (was 0.28) and 0.10
joining (was 0.21, where the notch's steep walls make that about half per
pixel of outline); the neck's middle keeps the centre strength. Joining, the
notch walls now continue the caps' full-strength ring a little further down,
so that notch reads slightly darker than before. `GlassBlobTest` unchanged
(0.42 / 0.90); real-shader filmstrips at 60 and 144 Hz.

### Slice 6: scrolling — 2026-09-27

- `GridScroll.qml` is the Grid's scrolling body. It now spans the whole panel
  body, so rows scroll up under the header and down to the bottom edge; cells
  still lay out from the header's lower edge, so `contentY` 0 shows the first
  row just below the header and the keyboard reveal is unchanged (it measures
  against `bodyHeight`, the height between the header and the bottom
  padding). It sits on whole device pixels, under the header's items, and a
  guard over the header strip keeps cells scrolled under it from taking hover
  or clicks (wheel events still scroll).
- Edges (`surfaces/ScrollEdges.qml`, `edgeblur.frag`), the body's layer
  effect while there is anything to scroll: each row gets a Gaussian of its
  own width, across the rows in one pass and down the columns in the second,
  which also fades. Under the header the blur grows from nothing at its lower
  edge to a 10 px sigma at the panel's top, while the content fades out over
  the strip's lower 60% so the title stays on clear glass and the subtitle
  sits over it at about half strength. At the bottom a 44 px strip blurs to
  3.5 px and fades to 35%, as the mockup's last label lines do, and scales
  out over the last 44 px of scrolling, so the end of the content is sharp.
  Rows outside the strips pass through untouched: against the same scroll
  position rendered without the effect, labels match exactly (a centred
  label on a half pixel can round to the next device pixel).
- Scrolling (`ScrollMotion.js`, pure and node-tested) replaces Flickable's
  own. On Wayland a mouse wheel sends notches with no phase and a touchpad
  sends pixel deltas between ScrollBegin and ScrollEnd with no momentum of its
  own; Qt 6.11's Flickable rejects a notch at an end outright and caps a
  touchpad's overshoot by speed, so there was no bounce to tune. A touchpad
  now moves the content with the fingers and, past an end, follows ever less
  (Apple's rubber band, x px past showing as D (1 - 1 / (1 + 0.55 x / D)) for
  the viewport height D: 200 px pulled shows as about 95). On release it
  springs back (critically damped, no overshoot into the content) or carries
  on with momentum (0.4 s time constant), which running into an end bounces
  past it (speed capped at 2000 px/s, about 40 px) and settles exactly on it.
  A wheel notch eases three lines (72 px, as Flickable) over about 0.25 s; a
  notch pushing past an end bumps past it by a fifth of the excess (about
  14 px from rest), the spring's speed solved exactly from its closed form,
  which also steps the springs so the motion does not depend on the frame
  rate. At rest the content lands on the device grid.

Validation: `stacks/scroll-motion.test.cjs` 11/11 (in `release-check.sh`):
1:1 touchpad movement, a monotonic rubber band with a spring back that never
overshoots, momentum that stops inside the bounds or bounces 20–90 px past an
end and settles on it, no momentum after resting fingers, notches adding up,
wheel bumps of 3–25 px from rest or just short of an end, 60 against 240 Hz
within 1 px, picking up mid-bounce without a jump, bounds shrinking
mid-motion, programmatic scrolls stopping motion. `InteractionTest.qml` in the
headless KWin, both variants: a real wheel notch scrolls 72 px and settles, a
notch past the top bumps above it and settles at 0, and a cell under the
header takes no hover while the same cell below it does. Hosted tests pass;
`release-check.sh` green. A rig-only harness (a patched copy of the UI via
`SURFBOARD_QUICKSHELL`, nothing in the repository) captured the real Grid on
Downloads over the wallpaper at the top, middle and end of its 1361 px range
and filmed wheel and touchpad bounces at both ends at 60 Hz. With the rig's
client on the machine's GPU (Radeon 880M), 16 wheel notches rendered at the
output's 60 Hz with the render thread's submission at 0 ms median with and
without the edges; GPU time was not measured. Live feel (rubber band,
momentum, bounce) and the strips' strength are the user's to judge; the
constants sit at the top of `ScrollMotion.js` and in `GridStyle.qml`.

**Live fix: no scrolling at all.** The first build (pkgrel 15) took no wheel
or touchpad input live, while every rig test passed. Qt Wayland registers a
single pointing device per seat on KWin, a touchpad (for pointer gestures),
and labels every wheel event, a mouse wheel's too, with the seat's primary
pointing device, which is then that touchpad; touchpad scrolling is also
marked as system-synthesized. A WheelHandler takes only mice by default and
drops synthesized events unless it takes touchpads, so it dropped everything.
The rig's events came from Qt's generic mouse (the headless KWin has no input
devices), and Flickable, which scrolled before, never checks device types.
The handler now takes mice and touchpads. CTest `gridscroll` loads the real
`GridScroll.qml` (with a stand-in for Quickshell's `env`, the only Quickshell
API the surfaces use), registers only a touchpad device as Qt Wayland does,
and sends a mouse-wheel notch and a touchpad swipe through the platform event
path: both were dropped before the fix and scroll after it (the notch settles
72 px down; the swipe moves the content 90 px with the fingers and its
release coasts on).

**User nits (pkgrel 16), fixed.** Live, the scroll feel was right apart from
four things. (1) A touchpad flick carried no momentum at any speed: the
release speed counted movement only if the fingers had moved within 50 ms of
ScrollEnd, and a touchpad reports the lift a few frames after the fingers
last moved (libinput's lift detection), so it read as zero. It now takes, as
GTK's kinetic scrolling does, all movement in the 150 ms before the release
over that whole time: a flick with a 60 ms lift gap now leaves at 811 px/s
and coasts 315 px (it stopped dead before), and a pause of 200 ms still
releases without momentum. (2) A wheel pushing past an end kicked a bump per
notch, quick and bumpy under a spinning wheel. Notches past an end now
stretch the same rubber band as the touchpad (0.4 px of pull per px pushed),
which the content glides into and holds while notches keep coming, and 150 ms
after the last one it springs back with the touchpad's spring: one notch
stretches about 15 px, eight quick ones about 100 px, monotonically out and
back. (3) A Grid that fits showed no blur when bounced: the edges were only on
while there was anything to scroll; they are now always on, since rows
between the strips pass through untouched. (4) The header's content vanished
in the strip's top 40% under the strongest blur, leaving an empty band: it now
blurs to 7 px and fades to 30% over the whole strip, reaching the panel's top
like the bottom strip (which the user kept as it was).

Validation: `scroll-motion.test.cjs` 13/13 (new: a flick through a 60 ms lift
gap keeps momentum and a faster one coasts more than twice as far; notches
past an end stretch monotonically, hold, return without crossing into the
content and settle exactly), CTest 6/6, InteractionTest both variants (the
wheel bounce now waits for the band's release), both hosted tests. Rig
captures: the header strip mid-scroll and at the end, and a disposable
nine-image folder that fits bounced at both ends, blurring under the header
and at the bottom edge.

**Nits after slice 6 (pkgrel 18).** (1) The header strip now starts 10 px
below the header (`GridStyle.headerEdgeBelow`), so rows begin to blur just
before they pass under it; the hover guard stays at the header itself. (2) A
mouse wheel pushed past an end kept stretching at nearly the same rate: its
band used the touchpad's rubber band, which tightens towards the viewport's
height (711 px), so notch after notch added 15, 14.8, 14.2 px and forty
notches stretched 335 px. The wheel's band now tightens towards 120 px: the
first notch still stretches about 14 px, each further one less (11, 9,
7.5 px…), and forty stay under 120 px. The touchpad keeps its curve. New
test: a spun wheel's stretch per further notch shrinks by at least 15% each
time the notches double, and forty notches stay under 120 px (the old curve
fails it).
Then (pkgrel 19), accepted wheel feel extended: the touchpad's band now
tightens the same way, towards 130 px instead of the viewport's height
(pulling 50, 100, 200, 400 and 800 px past an end shows 23, 39, 60, 82 and
100 px, against 26, 51, 95, 168 and 272 before), and the header strip
reaches 120 px down (30 px below the header). Bounds no longer carry the
viewport height, which only the rubber band used.

### Cosmetic pass — 2026-09-27

The user retuned the Grid live; the review kept their values and moved them
into `GridStyle` where they belong:

- Cells are 166 × 232 with 22 px sides (were 161 × 218 and 20), so the panel
  is 1040 px wide and every column lands on whole device pixels at 1.5.
- Labels: names in Inter 14 px at weight 600, size and kind 13 px at 550,
  both tracked −0.1. Rows are 19 px, and size and kind rows are 18
  (`detailRowHeight`, the name row scaled by the font sizes), so the
  selection fill pads the smaller text as it pads the name. Names are white
  at 0.85, size and kind at 0.5. The selection fill is white at 0.2 instead
  of the mockup's blue; the search field's text selection follows it, and its
  text takes the new 550 weight.
- Header: title and count at 15 px (were 16); the title in MacWhiteLabel's
  main variant at weight 690 (was bold), tracked −0.1 (was +0.2); the
  subtitle's baseline at 61 (was 63). The spinner is 15 px, 10 px after the
  title, with spokes at least 1.8 px, in the title's Mac white:
  MacWhiteLabel's main-variant effect layer and the title's 0.48 opacity.
- Pill: a white 0.1 fill and the glass's dark ring at 60% of the tooltip's
  (`GridStyle.pillFillColor`, `pillRingStrength`). GlassBlob keeps the
  tooltip's values by default, so `GlassBlobTest` still compares it with the
  painter.
- Header strip: blur 12, reaching 15 px below the header, content fading to
  0.1 (were 7, 30 px and 0.3). At 1.5 that sigma is 18 device px and the
  kernel reaches 45 px, inside the shader's 60 px cap.

**Label measurement fix.** Since slice 2 each label measured its rows (the
wrapping and the fill's widths) with its own `FontMetrics`. A component's
bindings run before its children's, so the rows were measured while those
still held the default UI font (GitLab Sans here), and never again, since
`advanceWidth()` records no dependency. Names came out about a pixel off
either way; with the smaller size and kind text, those rows padded 12 to
15 px instead of 7. The two metrics now live in `GridStyle`, a singleton that
is complete before any label reads it (one pair for all cells instead of 100
objects): every row pads 7 px plus its glyphs' side bearing, and names wrap
where the drawn text runs out.

Validation: `InteractionTest.qml` checks a label's rows against the widths of
its drawn text (a copy with label-local metrics fails it: "Plain text
document" measured 135.8 px against 122.4 drawn), and its pointer checks take
cell positions from the Grid's geometry (its 524 px window now fits two
columns, centred). Both variants pass in the headless KWin, as do
`GlassBlobTest` (0.42 / 0.90, unchanged) and both hosted tests. Headless
captures of Downloads before and after the clean-ups match in the header and
the pill; only the labels change.

### Click to select — 2026-09-27

Hover no longer selects, which made the Grid unlike a file manager (user).
Hover only highlights, at half the selected look (`GridStyle.hoverOpacity`):
the thumbnail square and the label fill, with the text colours unchanged.
Arrow keys still select. A press selects (either button; a right click then
asks for the menu), a double click opens, Enter opens the selection; Fan still
opens on a single click (`FilePointer.clickSelects` is the Grid's). An item is
its thumbnail square and padded text rows (a typed `containmentMask`: Qt
ignores a mask whose `contains` is untyped); the rest of a cell, the margins
and the header's empty space are empty space, and a press there clears the
selection. With nothing selected, keys start at the first item (End: the
last). A selected thumbnail square now shows 60% of its lift
(`selectedSquareOpacity`), fainter than the label's fill: +17/255 over the
glass in a capture, hover +8.

Pressing an item or empty space takes focus from the search field, which
closes when empty. Escape in an empty open field now only closes it and hands
focus back without selecting anything; with text it still clears and closes
the field, and a closed field's Escape dismisses the Grid. A fresh opening
selects nothing (user, pkgrel 25): the first arrow key selects the first item,
Home and End the first and last, a click the item under it. Search results
still select their first match, so Enter in the field opens it, and a refresh
without a search leaves nothing selected when the selected file is gone.

Validation: InteractionTest in both variants (a fresh opening selects
nothing, the first arrow key and Up select the first item, End the last,
Right by a real key press; hover highlights without selecting, a click selects without opening, a double click opens, a right
click selects and asks for the menu, empty space deselects and closes an
empty field, Escape closes an empty field without dismissing or selecting;
the drag gesture now starts on the thumbnail), both hosted tests. A rig
capture hovering a cell next to the opening's selection shows both looks.

### Grid messages — 2026-09-27

An empty folder and a search without matches no longer show a tooltip pill in
the Grid: they say "This folder is empty" or "No matching files" in the
Unavailable state's subdued title style, without the glyph, in the same place.
`GridUnavailable.qml` became `GridMessage.qml` (optional glyph, title, detail)
for all three. The wording follows the result on screen, so clearing a search
does not flash "This folder is empty" before the files return. Fan keeps its
pill.

Validation: InteractionTest in both variants (empty folder and empty search
wording, the wording held until the next result, the message clearing when
files show), both hosted tests, and a headless capture of an empty folder.

### Header pill backdrop — 2026-09-27

User request: the header's glass pill (Open in file manager, Search) blurs
what scrolls behind it, so it reads as a layer over the header's progressive
strip rather than a window into it. Kept on the condition that it costs
nothing measurable, and accepted live on pkgrel 29 ("more correct and
beautiful"). No toggle of its own: a global reduce-transparency switch is in
the ROADMAP's far future instead.

- **Look.** Under the pill's silhouette, rows scrolled under the header show
  an even Gaussian (sigma 12, `GridStyle.pillBackdropBlur`, the strip's
  strongest) of what the strip shows there, faded as the strip fades it,
  instead of the strip's own blur, which runs from about 10 px at the pill's
  top to 3.6 px at its bottom. Nothing is behind the pill until the Grid
  scrolls, so an unscrolled Grid is unchanged.
- **Mechanism.** `surfaces/HeaderBackdrop.qml` renders two small textures
  over the pill's area on the device grid. The first is the scroll body's
  layer (already a texture, for the edges) blurred across its rows and then
  down its columns (`backdropblur.frag`, one pass per axis at half
  resolution; the rows reach above and below the area as far as the second
  pass does, and nothing beyond the scroll body counts). The second is the
  pill's silhouette: `GlassBlob` in a new coverage-only mode, bound to the
  glass's shape, so it follows the split. The edges' second pass
  (`edgeblur.frag`) mixes the first into its output by the second, two
  lookups. The area is the capsules' extent at rest and the whole glass item
  while they move. Neither texture updates unless rows are scrolled under the
  header (`contentY > 0`), and the backdrop fades with the pill's opacity.
- **Cost.** Headless KWin on the machine's GPU (Radeon 880M), Downloads, the
  same build with the backdrop on and off (a rig switch), two runs each, GPU
  frame times from Qt's timestamps (`QSG_RHI_PROFILE=1`,
  `QSG_RENDER_TIMING=1`). Wheel scrolling with rows under the pill: medians
  0.302 and 0.331 ms on against 0.288 and 0.319 off. Opening the search field
  while scrolled: 0.179 and 0.187 against 0.166 and 0.169. Identical runs
  differ by about 0.03 ms. Unscrolled, it does no work; its textures take a
  few hundred KB. Two first attempts cost more. The vertical pass inside the
  edges' full-panel pass cost about 0.1 ms per frame (a long dependent loop
  on a small cluster of pixels), and freezing either texture did not change
  that. Binding the textures to the edges' first pass as well re-rendered
  that full-panel pass on every silhouette update (+0.19 ms while the pill
  morphed). The small offscreen passes measured free.

Validation: `InteractionTest.qml` in both variants, twice. At rest the
backdrop and its textures stay off; a wheel notch turns it on, its area on
the device grid around the silhouette. With 16 px black stripes scrolled
under the open field, horizontal detail there (against a grab with nothing
under the field, which takes out the glass) falls to 0.13 of the backdrop-off
value: the strip alone leaves the stripes at about ±40 levels, the backdrop
±5. Just below the field, over the same stripes, nothing changes. With a
sigma of 2 the check fails (0.85). CTest 6/6 (`gridscroll` loads GridScroll
without a backdrop), `GlassBlobTest` unchanged (0.899 / 0.424), both hosted
tests and the package's `check()`. Rig captures of Downloads scrolled 160
and 330 px, pill closed and search open, with and without the backdrop
(`bd-*` runs). Not filmed: the split frame by frame with rows under it (the
silhouette and the glass share their shape bindings).

### Touchpad scrolling after macOS, and Settings scrolls as the Grid — 2026-11-08 (package releases 127–129)

The user, live: "repeated flicks should add to the existing momentum, but
currently it interrupts or almost stalls the ongoing scroll. And fast flicks
don't scroll fast either. The scroll has a constant speed. Mouse was all
good." And of Settings: about 6–7 flicks to reach the end of Appearance, no
overscroll; "I need identical scrolling in Dock Settings just like Grid."

**Measured first.** A throwaway PySide6 window on the live desktop logged
every wheel event Qt Wayland delivered (event time, phase, deltas) while the
user flicked and dragged, in steps: three runs (`~/dev/surfboard-grid-rig/flicklog`,
README). Qt Wayland sends ScrollBegin and ScrollEnd twice per gesture,
updates every 7–8 ms (about 128 Hz), and the lift 6–65 ms after the last
movement. Flicks are short (2–17 events) and the fingers speed up until they
lift: over the last 40 ms about 3,500–4,700 px/s for gentle and normal
flicks, 5,400–7,400 for hard ones. libinput does not accelerate touchpad
scrolling, so that is the whole range. Resting fingers send nothing, and the
deltas are uneven event to event (27, 49, 31 px at one speed). The panel runs
at 120 Hz: content moved per event got two events in 8 % of frames and none
in 1 %.

**Release 127** (tried live) kept per-event tracking and fixed the release:
the fingers' speed at the lift with a gain, momentum carried under the
fingers. The user: mostly good, but medium flicks felt off, a drag with the
fingers down felt throttled and did not go far enough, and quick alternating
flicks were crooked. Replayed against the logs (120 Hz frames, events handled
2 ms late), 127 still stalled at most lifts (the content held still until the
lift was reported, then jumped to the throw speed), changed speed at the lift
(the gain's 0.7 below 2,500 px/s braked medium flicks visibly), and killed
momentum in one event on a reversal: 24 stalled frames across 29 alternating
flicks, speed jumps up to 8,000 px/s in a frame.

**Release 128: rebuilt** (`stacks/native/ScrollMotion.js`, constants at the
top; events and frames separate, so recorded gestures play through it):

- Frames draw the fingers' path between their events' own times, 12 ms in
  the past (a little more than one event interval), so the content moves
  evenly whatever the touchpad's and the display's rates. `WheelClock` gives
  each event's time and the current time on the same clock.
- Tracking is accelerated, as macOS does it: content speed = fingers' speed
  × (1 + (speed / 4,500)^0.8), at most 3, never past 16,000 px/s. Slow drags
  stay near 1:1; a normal drag moves about 1.3 times as far, a flick about
  2.2 times while touching. An 8 ms first-order lag (computed exactly per
  frame) evens out the uneven deltas the gain would magnify.
- After the last movement the content carries straight on, decaying with a
  0.28 s time constant: momentum starts at the content's own speed, with no
  hitch while the touchpad has yet to report the lift. No lift within 70 ms
  (20 ms when the fingers were slowing down) means resting fingers: the motion
  brakes (35 ms). After the lift, momentum is the closed-form continuation of
  the same path through the same lag, so it does not depend on which frame
  sees the lift.
- Momentum running when fingers land keeps going under them and adds to the
  throw (flicks add up, to the limit). Fingers moving against it brake it in
  15 ms (a turn of about 50 ms, no stop or leap); fingers still, or much
  slower than it after 60 ms, brake it in 35 ms.
- Events handled later than the render delay keep their spacing: the
  gesture's times shift later as a block (found by the native test: squeezed
  together, a late flick left at the 16,000 limit).
- Rubber bands, the bounce and the whole wheel path are unchanged.

Replayed against the same logs, 127 → 128: stalled frames 5 → 0 (normal
flicks), 14 → 0 (back-and-forth swipes), 24 → 2 (alternating flicks; the two
are the speed crossing zero as it turns); the largest frame-to-frame speed
change at a lift 4,830 → 410 px/s (normal), 8,010 → 1,401 (alternating).
Normal flicks travel about 1.4 times as far as 127's, hard ones further;
drags move 1.3 times as far.

**Release 129.** The user, on 128: "Just phenomenal! Its perfect now!", with
one nit: a two-finger drag (no flick) should scroll further; it took a couple
of drags to get anywhere. The recorded drags spread over all finger speeds (a
third of their distance under 500 px/s, a third at 2,000–4,000), where the
gain was 1.1–1.8. A drag term now adds 1.4 × (1 − e^(−s / 300)) ×
e^(−(s / 2,000)²): the gain is about 1.9 at 250 px/s, 2.35 at 1,000, 2.0 at
2,000, and gone by flick speeds (unchanged from 4,500 px/s up); the content's
speed still rises with the fingers' at every speed (tested). Replayed: drags
move 2.1 times as far as the fingers (1.3–1.4 before), normal flicks 3–5 %
further, hard flicks and rapid repeats unchanged. Fingers that were slowing
down now count as resting after 12 ms and brake in 20 ms (were 20 and 35), so
the stronger drag still slides under 10 px once they stop.

**Shared with Settings.** `MomentumFlickable.qml` (a non-interactive
Flickable with the WheelHandler, the frame clock and the motion), the motion
and `WheelClock` live in the native module, since Settings is its own
Quickshell shell (relative imports outside it resolve to `qrc:/qs-blackhole`).
`GridScroll` and Settings' `SectionPane` both build on it. Writing contentY
directly (keys, the scrollbar drag, Flickable's fixups) stops any motion
there; `scrollTo()` jumps, `glideTo()` eases like a notch, `stop()` halts in
range. At rest the content lands on the device grid except exactly at an end.
For Settings that means: the touchpad as above and rubber bands at both ends;
a wheel notch moves the Grid's 72 px (WebKit's 40 before); keys and the
focus reveal glide with the wheel's spring (the 16 %-a-frame lerp is gone);
a pointer-opened menu stops any scroll in place, a keyboard-opened one
finishes it; Ctrl+wheel stays inert; past an end the overlay scrollbar's
thumb shortens against that end of its track, down to 10 px.

Validation (129): `scroll-motion.test.cjs` 23/23, rewritten for the
frame-driven model (even frames between events, drag and flick gain with the
content's speed rising monotonically, no hitch through the lift
whatever its gap, resting fingers braking, flicks adding up to the limit,
reversals turning without a jump, late events keeping their spacing, rubber
band and bounce, frame-rate independence, doubled phases, a recorded flick,
and the wheel's notch, band and bump unchanged); node 285/285. CTest 13/13:
`gridscroll` drives the real GridScroll with device-typed touchpad events,
including a flick handled 60 ms late in one burst that leaves at about
10,400 px/s from its events' times (handling times instead give 16,000:
checked); the Settings suites (125) include a notch landing on 72 px, notches
past the top stretching and settling at 0, and Ctrl+wheel staying inert.
`InteractionTest.qml` in the headless KWin, both variants, passes (offscreen
it fails the backdrop check, at HEAD too: blank grabs). Rig `settingskeys`
(`momentum-set2`): drive rc 0, the Settings instance log clean. The rig's
`settingsshots` axis counts assume 60 px per fake event (now 108).

Limitations: a touch-down without movement is invisible to the app (libinput
sends no scroll events, and Qt 6.12 does not bind Wayland's hold gestures), so
momentum keeps going until the fingers move; resting fingers brake it only
after they have moved. libinput itself drops some flicks (too short for its
two-finger threshold, or within disable-while-typing after a key). Tracking
lags the fingers by about 20 ms (render delay and smoothing). The constants
come from one touchpad and three logs; the feel is the user's to judge.
`QT_LOGGING_RULES=surfboard.scroll.info=true` logs each release (fingers'
speed, lift gap, carried momentum, throw) in the stacks or Settings log.

## Bell rim (2026-11-09, package release 131, user-verified)

The look aimed at is Rex's glass, measured from a screenshot. The top and
bottom light is strongest mid-edge and falls to 0.70 of that at the ends, as
`0.85 + 0.15·cos(2π(t − 0.5))` at any panel width. A thin rim runs down each
side, strongest at the corners and gone at mid-height. The glow under the rim
falls off fast, then slowly. Rex's rim is also a gain on the colour under it
(about 1.9× plus a white floor); that needs the backdrop and is left out.

`tooltip::Paint::bellRim` (set by `PlatePanel`, so the Grid only) replaces
`paintContinuousArrowLight` with `paintBellLight` in
`stacks/native/tooltippaint.cpp`:

- The glow and the rim become A8 maps at device resolution, their contour
  bands added at full strength.
- The fades, the bell and the side rim (0.35 × the rim, times
  `|2t − 1|` down the body) are applied per pixel.
- The sum goes into the panel's colour channels with triangular dither,
  alpha untouched (plus-lighter as before).
- The glow's ramp is `exp(−2.5u)`, rescaled to end at 0. It replaces the
  linear ramp, whose stop at full depth drew a line.

The old glow banded because the Grid's 0.026 glow is about 7 code values at
its edge. Built in 8 bits at that strength, those values made contour lines
2 to 6 device px apart, and an 8-bit fade mask then multiplied them.

Harness (scratchpad, live `stacks.grid.glass` values, 640 × 480 at 1.5):
- Old glow at mid-width: runs of 3 to 7 equal rows.
- Bell glow: dithered with no runs.
- Rim row across: 80 at the ends, 100 mid-edge.
- Side line: +11 near the corners, +6 at a quarter of the height, 0 at the
  middle.
- At the same settings the glow is dimmer than the linear one (about 0.6 of
  its integral) and the rim is crisper (device resolution, not 1× upscaled).
  Soft glow intensity tunes it.

Rig `gridbell-1` (iconglass, step `stack`, `RIG_STACK_VIEW=grid`): the Grid
renders, with the pointer intact.

Package release 132 gives the window-preview popup the same light
(`thumbnailer/popup.qml`, `bellRim: true`; docs/thumbnail-popup.md). Its rig
run (`popupbell-1`, thumbglass `session-live.sh`) renders the bell light and
the pointer cleanly.

Full repaint cost (scale 1.5, median of 30):

| Size | Old light | Bell light |
|---|---|---|
| 640 × 480 | 4.30 ms | 4.47 ms |
| 420 × 260 | 1.89 ms | 2.38 ms |

The dock plate, tooltip and Fan pills keep their own light by choice (user,
2026-11-09: they match macOS). The rim's colour gain is the next step, in
Better Blur DX (ROADMAP backlog 0).

### Faster bell light (package release 133)

The release-132 bell light cost about 0.5 ms more than the old light at
popup size. A stage profile (scratchpad `prof.sh`, 420 × 260, plate glass)
put 1.26 ms in the band strokes (26 glow contour rings and 2 rim rings at
device resolution) and 0.55 ms in the per-pixel pass. The strokes split
about evenly into tessellation and raster; the raster grows with scale².

Now:
- The glow map is built at logical resolution, one contour band per pixel as
  the helper builds its light, only in the top and bottom rows its fade lets
  show, with a curve tolerance of 0.5. The final pass reads it bilinearly.
- The rim stays at device resolution, so it is as crisp as before.
- Rows the glow does not reach across are visited only in the side columns:
  the reach plus the corner radius, because contour corners curve in by up
  to the radius.
- The dither hashes once per pixel, with a seed per row.

That also removed a ripple. At device resolution the glow rings sat 1.5 px
apart on a 1 px grid, a 3-row beat the dither could not hide (visible above
the pointer at plate glass strength). At logical resolution every row gets
the same coverage.

Against the release-132 render (harness `abdiff.sh`, HEAD vs working copy):
- Grid size: max 3, dither noise.
- Popup size: the ripple gone, and up to 8 code values on the pointer's rim,
  where the glow carried into the pointer is now built at logical
  resolution, as the pre-bell light built it.

Full repaint cost (scale 1.5, median of 30):

| Size | Old light | Bell, release 132 | Bell, release 133 |
|---|---|---|---|
| 640 × 480 | 4.17 ms | 4.47 ms | 2.80 ms |
| 420 × 260 | 1.84 ms | 2.38 ms | 1.79 ms |

`CAIRO_ANTIALIAS_FAST` on the glow saved only 0.03 ms more and moved four
corner pixels by 5, so it is not used.

### The header pill (package release 133)

The Grid header's folder/search pill (`GlassBlob`, `glassblob.frag`) takes the
same light behind the shader's `bellRim` uniform. `HeaderActions` sets it; the
coverage-only silhouette and every other GlassBlob leave it off.

- The shader evaluates the contour bands per fragment, added as
  `paintBellLight` adds them: the glow on 1× rows read bilinearly with the
  exponential falloff, the rim over the device pixel's footprint.
- The side rim follows `|2t − 1|`.
- Each capsule has its own bell, shared by the weight across the bridge as
  the dark ring's gradient is.
- Triangular dither from a float-only hash (the shader also bakes for GLSL
  without unsigned integers), fixed per screen pixel.
- The pill wears the tooltip's glass values, so its glow is short and faint
  and the bell and side rim are what show.

Rig `pillbell-3` (scratch scene, the user's tooltip glass at 1.5):
- The rest pill's rim row across went from 101–104 flat to 94 → 107 at the
  centre → 96.
- `GlassBlobTest` passes with the bell off (capsule mean 0.694, max 12; pair
  mean 0.676, max 12), so the at-rest match with the Fan pills holds.

### Safari's pill glass (2026-11-23)

The user asked for the header pill to wear the newer bell light, with a
reference screenshot of Safari's toolbar on macOS 26 (sidebar, back/forward,
a round button, the address field; 2x, dark appearance). The shader's bell
now takes the painter's shape fields (`bafb199`): `bellEnds`, `sideRim`,
`sideRimMiddle` with `sideRimCurve`, `bellFalloff` and `lightColor`, as
GlassBlob properties whose defaults are the old constants. GlassBlob's glass
values (rim, glow, ring width, opacity, centre strength, corner reach) can now
be set per item; they still default to the tooltip's.

Measured in Safari's address field (light added over its fill of 40, on a
backdrop of 17):
- Along the top centre, per 0.5 pt: +64, +37, then a glow of +13, +10, +8,
  +6, +4, +4, +3, +2 … gone by about 6.5 pt; the bottom is the same.
- The top light is flat along the field and dims only within about 1.5 cap
  radii of an end.
- Round a cap, as a share of the top centre: 0.72 where the cap starts, 0.52,
  0.31, 0.25, 0.17 and 0.05 every 15 degrees, nothing at mid-height. That is
  the bell light's old side rim (0.35 · |2t − 1|) plus a top light that fades
  sooner than the painter's.
- A dark ring, one device pixel of 5 at the cap's middle, fading out by about
  45 degrees up the cap, absent along the top and bottom.

The context menu's glass (Rancho's `menu_glass_side_rim_middle=0.7`) keeps a
rim at mid-height, which Safari's caps do not have, so the pill follows Safari
(user decision). In a scratch scene at 1.5 on Safari's backdrop, the user's
tooltip glass gave a cumulative light of 21, 39, 45 and 46 (code values ×
pt) within 1, 2, 4 and 7 pt of the outline against Safari's 50, 62, 72 and 78,
and its ring darkened the cap's edge pixel by 1 against Safari's 12. The pill
now has its own glass (`GridStyle.pill*`): rim 0.8 / 0.24, glow 8 / 0.07 with
a falloff of 3.5, ring 0.75 pt at 0.6 with no centre strength. That gives 48,
64, 75 and 79, the rim in the outline's first pixel as Safari's, and a ring
4 darker at the cap's middle (spread over 1.5 device pixels, where Safari's
is one pixel at 2x). Round a cap it gives 0.70, 0.65, 0.62, 0.32, 0.15, 0.07
and 0.02.

The pill's outline changed too (user: the tooltip's corner read boxy next to
Safari's). Fitted to the left cap of Safari's address field (46 edge rows
between 0.3 and 0.95 of the radius from the middle), its p-norm exponent is
1.95 (rms 0.010 of the radius), a touch rounder than a circle (0.014); the
tooltip's corner (k 0.6073, 2.18) misses by 0.047. The pill now takes
`GridStyle.pillCornerExponent` 1.95 for the glass, its blur silhouette and
SplitMotion's geometry; the scene's cap went from 0.048 to 0.017 off Safari's.

Left as they are:
- The bell across the width stays at 0.70 at the ends. A flat top (1.0)
  matched Safari's long field but lit the cap shoulders at 0.9 to 1.0.
- Between 15 and 30 degrees up a cap the light is still about twice
  Safari's: the painter's top fade spans about a quarter of the pill's height.
  Matching it needs a shorter fade, which the painter does not have.

`GlassBlobTest` still passes with the bell off (defaults: capsule mean 0.424,
max 12; user values: 0.899, max 9). Rig runs: `grid-rig/pillglass-base1`
and `pillglass-final2` (the real Grid, the user's config), and
`iconglass/runs/pillscene-2` to `pillscene-7` (scratch scene).

### Continuous caps and a lighter ring (2026-11-24)

After `fc074a8` the user found the rim and the dark ring a little too sharp
("I can see what makes up the glass"), the ring too dark, and a small sharp
shoulder where a cap meets the top and bottom, against Safari's back/forward
pill, which looks puffed in the middle and tapered at the caps.

Measured on Safari's back/forward pill (147 × 72 at 2x, R = 36): its top and
bottom edges follow a circle out to about 0.6 R from the end, then ease into
the straight edge over a tail reaching about 1.3 R, where a circle stops at
1.0 R. The 1.95 exponent made that junction worse, its curvature spiking at
the tangent point.

A corner box reaching c R along the long side, its exponent easing from
n_end at the tip to n_junction at the side, first fitted that pill and the
address field at c 1.48, n_end 1.95, n_junction 3.1. Built, its caps came
to a point (user): stretched 1.48 times at 1.95, the tip's radius of
curvature is 0.68 R. The 2x crop was too coarse for the tip, and its ring and
rim biased the edge. Refitted on full-resolution macOS 26 pills (the Notes
toolbar's, R 104, both caps; a tab pill, R 94; 1,515 edge points, with the
edge detector's constant offset fitted out), the caps are:
- round at the tip (within 0.002 R of a circle for the first 30 degrees);
- 1.2 to 1.5% R inside the circle across the shoulders (45 to 90 degrees);
- 0.036, 0.023, 0.010 and 0.005 R below the top line at 0.8, 0.9, 1.0 and
  1.1 R, fading out by about 1.3 R.

c 1.18, n_end 2.05, n_junction 2.25 fits them (rms 0.0065 R; a circle 0.0089,
the pointed fit 0.0086, the tooltip's 2.18 more): a round tip, shoulders 0.9
to 1.7% R inside the circle, and a tail of 0.018, 0.007 and 0.001 R at 0.9,
1.0 and 1.1 R that ends at 1.18 R.

- `capsuleDistance` (glassblob.frag, mirrored in SplitMotion.js and the
  split-motion tests) takes `capReach` and `capJunctionExponent`; its
  distance is the corner's level set (f − 1) / |∇f|. With the defaults (1
  and cornerExponent) it is the old formula, so other GlassBlobs and
  `GlassBlobTest` are unchanged (defaults mean 0.424, max 12; user values
  0.904, max 9). A capsule too short for the reach eases back to plain
  corners, so the round folder button stays round (within 0.25 px of a
  circle).
- At rest the folder's round capsule would stand a fraction of a px out of
  the pill's new shoulders and bring the old shoulder back on the left.
  `ce82707` drew it 0.5 px smaller there (`folderInset`); that left a step in
  the merge and was replaced by a clip (below, "Merging without snaps").
- The ring's opacity is 0.4 (user: grey rather than dark; kept black-over,
  not a probed plus-darker).
- Softer edges were tried and dropped (user, with the round caps): an
  `edgeSoftness` widening the rim's and the ring's pixel footprint by 1
  logical px took the top rim from 60, 25 to 50, 35 (code values per device
  row). The rim and the ring are as crisp as in `fc074a8`.

Tests: split-motion gains four (the shader copy and SplitMotion agree; the
top edge within 0.01 R of the full-resolution pills, a round tip and the
round button; at rest the folder inside the pill; the split never lifts the
outline and keeps a rounded junction, with the continuous caps). Rig:
`iconglass/runs/pillscene-8` and `pillscene-9` (scratch scene; the pointed
and round fits against Apple's pills) and `grid-rig/pillglass-final3` and
`pillglass-final4` (the real Grid, pointed and round). Not checked frame by
frame: the split's motion with the new caps.

### Merging without snaps (2026-11-24)

The user saw the split pill snap as it merged back (`ce82707`). Analysed
frame by frame two ways:
- **Geometry:** SplitMotion stepped at 240 Hz with a JS copy of the shader's
  distance, the top edge traced per column each frame. A kink is a column's
  second difference over ±0.5 px where the edge is within 3 px of the top
  line.
- **Pixels:** the real HeaderActions filmed at 144 Hz in the rig (a scratch
  copy of stacks/ui with a filmstrip scene, every frame grabbed), and the
  change between frames summed over the top and bottom rim rows, where the
  field's text and caret do not reach.

Found in `ce82707`, and fixed:
1. **A 0.5 px step at the folder's cap centre for a third of a second.** The
   merge's flat bridge is tangent to the folder's circle at the top line;
   `folderInset` drew the folder 0.5 px lower. Kinks of 0.50 px in 81 of the
   241 frames of a second's merge at 240 Hz (32 opening). The folder is no
   longer drawn smaller; see "Snaps at normal speed" below for how the
   resting pill is drawn now.
2. **Notches where the bridge meets the continuous caps.** Its fillet arcs
   and flat top are tangent to circular caps; the field's continuous cap
   left a 0.2 to 0.4 px notch where an arc ends and a 0.14 px dip beside the
   flat top. While the bridge's arcs show, the facing ends (the folder's
   right, the field's left) are now circles (`facingCircle`, eased by
   `1 − melt` and over the last 3 px between the cap centres). The free ends
   and the resting pill keep Apple's caps.
3. **The rim's brightness jumped in one frame as the bridge went (and as it
   came, opening).** The shader blends each capsule's bell, ring and fades by
   a weight whose width is the bridge's radius clamped to 0.75 to 12 px; on
   the last frame of the merge the bridge (radius about 10,000) is removed,
   the width falls from 12 to 0.75 and the rim near the folder changed by up
   to 6 code values at once. This was older than the continuous caps. The
   folder's share of those terms (`folderShare`, the shader's `firstShare`)
   now eases from 0 at home to 1 over its last 6 px out, so the switch is
   masked. At rest the pill's rim differs from `ce82707` by at most 6 code
   values on a few pixels at the left cap (mean 0.03).

Measured after the fixes:
- Largest kink 0.066 px closing and 0.058 px opening. `ce82707` had 0.50
  (both ways), `fc074a8` 0.18 and the tooltip caps 0.13 to 0.14.
- No single-frame spike in the rim rows either way. Closing, the change per
  frame decays smoothly to rest, with one gentle hump over about 40 ms as
  the folder docks. Opening, the only step is the designed break (frame 43
  at 144 Hz).
- Tried and dropped: a 1 px smooth union between the bridge and the
  capsules. It cannot reach past the bridge's wedge, where the notch is.

Tests: split-motion's shader copy takes the facing circles and the clip, and
a new test keeps `folderShare` at 0 home, 1 apart and free of jumps.
Rig: `grid-rig/pillfilm-close1` to `close3`, `pillfilm-share0` (closing)
and `pillfilm-open1`, `pillfilm-share1` (opening); the real Grid at rest
`pillglass-final6`.

### Snaps at normal speed (2026-11-24)

The user still saw a snap at full speed (not at 0.25×), and the left cap's
shoulder tucking in once the folder was home: the motion ran on the round
folder's cap, the rest on the pill's continuous one. The filmstrip now
follows the app's own path (`moving`'s glyph layers on, settled at the end,
three rest frames either side), with the pill at the Grid's real place.

- **The glyphs' blur layers.** `MultiEffect` resamples its source unless the
  layered item is whole device pixels at a whole-pixel place; at blur 0 it
  then matches the plain item exactly (difference 28 against 5,300 off the
  grid). The search glyph (23 px, 34.5 device px) had its own layer, and the
  whole pill sits half a pixel low in the Grid (y 23 at 1.5: 34.5 device px).
  So each layer softened its contents the frame it turned on and sharpened
  them the frame it went off: measured at the Grid's place, the field text
  −16% at the start of closing and +15% at the end of opening, the search
  glyph +10% at the end of closing and −13% at the start of opening. The
  search glyph's layer is now on its 56 × 44 item; the field's layer item
  is floored onto the device grid with its contents at their exact place
  inside; and `deviceShiftY` (the Grid's snap(23) − 23) moves both layer
  items onto the grid and their contents back. Now −3% (the blur's own
  start), 0, −3% and −0.4%. The pill itself stays where it was: snapped to
  the grid its rim straddled two rows instead of one.
- **The melt's distance rescale** (which undoes the blend's compression
  between the caps) applied wherever the melt was on, and continuous caps'
  distances are exact only on the outline, so it nudged the light bands the
  frame the melt began. It now applies only within the blend's reach.
- **One pill once merged.** With the folder within 14 px of home (the bridge
  already flat by 24) the pair is drawn as one pill from the folder's end to
  the field's (`pillMerge`, the shader's morph by distance between the two
  shapes, eased between 24 and 14 px while the folder still travels fast).
  The folder shows only where its squash stands it out of that pill
  (`folderSlack`: twice its overhang), so the bounce is kept. The slack clip
  and margin of the previous round are gone. A split test checks the merged
  left cap against the resting pill's: within 0.016 px (the field's round
  facing end under the pill's faint tail).
- **Measured after.** Largest kink 0.017 px closing and 0.019 px opening (the
  JS copy of the shader, 240 Hz). No single-frame spike in the rim rows
  either way. The resting pill differs from the approved render by at most
  6 code values on a few pixels (mean 0.024).

- **The folder's stretch eases in.** It is proportional to the folder's
  speed, and from the open rest its spring gives it 294 px/s on the first
  frame at 144 Hz, so it squashed 5.5% at once (2.4 px off its height) and
  reached its 16% cap on the second frame: a jolt at the start of every
  closing, latent since the split was built (the user found it in builds
  from `949bce2` and earlier too). The stretch now follows the speed through
  a critically damped spring (`stretchSpring`, 90 rad/s: 90% in about
  43 ms); the "only once it has left the pill" gate stays instant, since a
  lagging stretch inside the pill would leave a step in the outline. The
  first frames now take 0.42, 0.85, 0.70, 0.50 … px off the folder, and no
  frame of a closing more than 0.85 px (2.38 before); the rim rows' change
  on the first frame went from 15,051 to 10,418, then ramps. Opening is
  unchanged: its stretch starts as the folder leaves the pill, at speed, up
  to 1 px a frame mid-flight.

Rig: `grid-rig/pillfilm-real0/1` (the app's path, before),
`pillfilm-half-noshift0/1` and `pillfilm-half-shift0/1` (at the Grid's
half-pixel place, before and after the layer alignment), `pillfilm-merge0/1`
(the merged pill), `pillfilm-ease0` (the eased stretch), `layerprobe-1` to
`3` (MultiEffect against plain), and the resting Grid `pillglass-final8`.

### The bridge flattens without a surge (2026-11-24)

The user felt the merge's jolt where the bridge's arcs flatten, quickly and
suddenly; the rest of the motion was fine (and the folder's eased stretch
made no visible difference). Latent since the split was built.

The drawn neck (the deepest top edge between the caps, from the JS copy of
the shader at 144 Hz) filled in three surges, one per term of
`waist = least + (joined − least)·f`:
1. the join, f crossing 0 (+1.64 px a frame), the touch itself;
2. at ~132 ms the capsules' circles began to overlap and their crossing
   height `least` rose with the square root of the overlap (0, 3.1, 5.6,
   7.5 px on successive frames): the fill sped up from 0.64 to 1.03 px a
   frame;
3. from ~165 ms `joined` went from the 14 px fillet's waist to flat over
   20 px of overlap while the folder still crossed 1.5 px a frame: up again
   to 0.84 px a frame, then stopped within ~35 ms.

Now:
- `waist = max(least, joined·f)` closing (equal to the old waist at f = 0
  and f = 1, opening untouched): the crossing height is a floor, so no V
  shows between the circles, rather than a term added on top. The pinch
  resuming a merge inverts it accordingly.
- Closing, the bridge flattens over 38 px of overlap (`closingFlatOverlap`)
  instead of 20, so it rides the folder's own slowing home. The span in use
  (`s.flatSpan`) eases between 20 opening and 38 closing over 60 ms, so a
  reversal mid-motion does not jump; opening's shapes are identical frame
  for frame to before.
- The merged pill's morph follows the span: from 16 to 3 px out closing
  (24 to 14 opening), alongside the last of the flattening.

The fill now slows from the join to a single gentle crest of 0.66 px a frame
and eases out over about 125 ms (0.60, 0.55, 0.51 … 0.05 px a frame), where
it peaked twice (1.03 and 0.84) and stopped within ~35 ms. Smoothstep and
smootherstep over 38 px measured alike (crest 0.66 and 0.64); 44 px went flat
only exactly at rest. Largest kink 0.022 px closing and 0.018 px opening; no
single-frame spike in the rim rows (`grid-rig/pillfilm-flat0`).

### Shader parity (2026-11-24)

The pill's outline existed in three copies: `glassblob.frag`, the
`capsuleDistance` in `SplitMotion.js` (for `fieldWaist`) and a full mirror in
`stacks/split-motion.test.cjs`, which the motion's geometry tests run on. The
two JS copies were tested equal; the shader was checked against them only by
rig films. Now there are two copies:
- `SplitMotion.outlineDistance(shape, x, y, g)` (with `bridgeDistance`) is
  the one JS mirror: `shapes()` output as GlassBlob draws it, without the
  melt rescale (which keeps the outline in place). The node test calls it
  through thin wrappers; the test that compared the two JS copies is gone
  (293 tests).
- `GlassBlobTest.qml` checks the shader against it on the GPU, after the
  painter comparisons: 17 `shapes()` states (continuous caps: rest closed and
  open, merged leaving and merging home, fillet arcs, arcs melting, the field
  blend's X, parted swell, closing swell and touch, flat bridge, the merged
  pill with the folder standing out of it; plain corners: rest, arcs,
  melting, parted, touch), placed as HeaderActions places them, in coverage
  mode at `inset` 0 (now settable), so 50% coverage lies on the outline. The
  right column and odd rows sit a half device pixel off the grid. Per partly
  covered pixel, the coverage is turned back into a distance with the
  shader's `coverage()` (slopes from the mirror's gradient) and the drawn
  edge's offset along the normal is compared with the mirror's; every pixel's
  coverage must also be within 0.25 of what the mirror gives.

At 1.5 in the headless KWin (`grid-rig/parity-3`): edge mean 0.0014–0.0031
device px per state, max 0.0586 (plain closing touch), 0 stray pixels, about
2 s. Limits: max 0.1, mean 0.006. A mutant mirror (`grid-rig/parity-mutant1`)
fails: a smooth union of k/3.5 instead of k/4 is off by up to 7.3 px with
hundreds of stray pixels; easing a cap's exponent linearly instead of by
smoothstep (about 0.05 px of shape) stays under the max (0.077) but lifts
every caps state's mean to 0.0096–0.038. The painter comparisons are
unchanged (defaults 0.899 / 9 and 0.853 / 8, user glass 0.424 / 12 and
0.425 / 12), and `glassblob.frag`'s compiled `.qsb` is byte-identical (only
its header comment changed).

Not covered: the melt rescale moves the fill's edge (`inset` 1 in the app)
under a melt and the mirror leaves it out; HeaderActions' mapping of the
shapes onto GlassBlob is repeated in the test, not shared.

### The blobs swell as they part and merge (2026-11-24)

The user asked for the split to feel more natural, after a reference film (a
round delete button splitting into Confirm and Cancel pills and collapsing
back, 60 fps, measured frame by frame from the pills' outline ring): while the
blobs part or merge they swell, then settle with a bounce. Measured, both ways
alike: the blob that stays (the source, then the one absorbing) grows to about
+25% in height, from ~+8% at 50 ms through +18% at 100 ms to its peak at
150–170 ms, is level again at 300–330 ms and settles through one undershoot of
-2 to -3% by ~480 ms; the blob that buds off grows about +15% leaving and
shrinks below two thirds as it is taken back in.

Now (`SplitMotion.js`): one swell spring (stiffness 450, damping 19: damping
ratio 0.45) follows the folder's speed (0.28 of its size per 1500 px/s, the
drive capped at 1.25), fitted to the film by least squares over both
directions (a velocity kick on the toggle fitted 3.5 times worse). Both
capsules swell alike: the folder by its squash, growing away from the field
(its facing end stays), and the field in height about the centre line (its
ends stay), so the gap between them, the bridge's timing and the break are the
unswollen ones (swelling the folder about its centre delayed the break from
0.30 to 0.41 s). The merge's morph (`pillMerge`) and the folder's share of the
per-capsule terms use the folder's unswollen end. The folder glyph rides the
folder's centre but does not scale with the swell.

At 144 Hz: opening peaks at +28.7% at 160 ms, level at 313 ms, -3.1% at
354 ms; closing +23.1% at 153 ms, level at 368 ms, -0.2%; at most 0.95 px of
height a frame; toggles at 30–240 Hz and stalls stay under 54.9 px (the glass
bleeds 8 px above and below). Rest times as before (opening 1.69 s, its wobble;
closing 0.74 s); resting shapes are exact.

Not taken from the film: the bud and the absorbing blob differ in size there
(the bud small, the other swollen). Unequal facing caps break the bridge's
model (its fillet radius is solved from the waist, and overlapping caps of
different sizes meet in a V with no neck to solve for), so both swell alike
here; the asymmetric version needs the bridge reworked for unequal caps.

Tests: two new split-motion tests (the swell's shape and timing, and its
bound); the merged-cap test compares with a pill of the current height; the
closing neck is measured on screen (the swell lifts the top line too) and may
brake up to 0.1 px a frame per frame, as it eases into the deflation (the old
stop braked at 0.17 and more). GlassBlobTest's parity states now include
swollen shapes (edge mean ≤ 0.0025 px, max 0.0695). Rig: `grid-rig/swellfilm-1`
(the app's path at 144 Hz, opening then closing), `swell-glassblob-1`,
`swell-interaction-2`. Verified live by the user ("now it indeed feels
natural").

### A touch glow on the pill (2026-11-24)

The user asked for the soft glow iOS 26's glass shows under a finger, after a
screen recording of Apple Music's menus (iOS 26.6.1, 30 fps; measured on one
held press against the frame before it): pressed, a soft Gaussian of light
(sigma ~64 pt, the centre ~31 luma brighter) comes up within ~100 ms (25%,
80%, 100% on successive frames) and follows the finger; let go, it spreads
out (its half-width 88 -> 175 px within 67 ms, ~2.5x by 133 ms) as its peak
fades as (1 + t/τ) e^(-t/τ) with τ ≈ 83 ms (within 0.04 of every sample), gone
by ~430 ms: the ripple. It is the glass's own tint brightened there; here it
is white light, as the bell light is.

Now:
- `TouchGlow.js`: the timing as pure functions of the time since the press
  or release (light and radius; a press during a fade picks it up where it
  is), tested against the samples (`stacks/touch-glow.test.cjs`).
- `glassblob.frag` (`touchGlow`): light added in a Gaussian about
  `glowCenter`, `glowStrength` of `glowColor` at its centre, inside the glass
  only and, with `glowCapsule`, only on one capsule; dithered where it adds
  half a code or more (beyond, dithering nothing scattered single codes over
  the glass). Strength 0 draws as before. Also in the Dual style.
- `HeaderActions`: pressing the folder or search lights the glass under the
  pointer (0.12 white, sigma 20 px, `GridStyle.pillTouchGlow*`), the light
  follows it while held, and letting go spreads it to 2.6x and fades it. Once
  the folder has parted, only its capsule lights. A click on search ripples
  as the split starts. A press starts at the pointer's radius, keeping only
  the light a fade left: picking up a faded glow's spread (2.6x) drew its
  first frames across the pill, then narrowed them to the pointer (found
  live by the user; `grid-rig/glowprobe-before` and `-after` log the glow on
  the frames after a real mouse press).

GlassBlobTest checks the glow on the GPU (one pair, unlit and lit in turn,
since the bell light's dither follows the screen pixel): +30 codes at the
centre, nothing 11 radii off, between the capsules or on the far side, and
with `glowCapsule` 2 nothing on the first capsule and +24 on the second. The
painter comparisons and parity states are unchanged. Rig:
`grid-rig/glow-glassblob-2`, `glowfilm-2` (a click on search, then on the
parted folder, at 144 Hz over an opaque backdrop: `grabToImage` onto a
transparent texture cannot keep light added to 10%-opaque glass),
`glow-interaction-2`. Verified live by the user.

### macOS 26's nav pill: proportions, ring and caps (2026-11-25)

The user compared the pill with two light-appearance shots: System Settings'
back/forward pill (2x, native) and Safari's (upscaled about 5x). Measured
from the dark outline ring (its centre line, subpixel):
- Both pills are twice as wide as tall: 119.9 x 59.9 and 294 x 146.4 px
  (2.00, 2.01); ours was 100 x 44 (2.27), the user's "a little wider".
- The ring does not vanish along the top and bottom as in the dark Safari
  shot the glass was fitted to: as a share of its darkness at a cap's middle
  it is 0.74, 0.64, 0.48 and 0.34 at 15, 30, 45 and 60 degrees up the cap
  (both shots), then about 0.34 along the top (0.45 along the bottom, where
  the drop shadow adds). Ours faded linearly across x from the tip and was
  gone by 48 degrees: 0.90, 0.60, 0.12, 0.
- The caps are close to round. Fitted error in radii (Settings, Safari):
  a circle 0.0045, 0.0072; our caps (2.05 / 1.18 / 2.25) 0.0053, 0.0108; the
  best joint fit 2.04 / 1.10 / 2.24 gives 0.0037, 0.0072. On the 44 px pill
  the two cap shapes differ by up to 0.35 px where the cap meets the top.
  The top edge's depth below the top line, 0.408, 0.200, 0.087, 0.024 and
  0.009 radii at 0.2 to 0.9 radii from the end (the Notes pills: 0.421,
  0.219, 0.098, 0.036, 0.023).

Now:
- The pill is 96 x 44, between the nav pills' aspect (88 here, where the
  glyphs crowded, 38 px apart at 25 px in; centred on the caps, 44 apart, too
  far) and the mockup's 100, leaning to the mockup (user). The glyphs sit 27
  px in from either end, 42 px apart as in the mockup; the folder's still
  eases to its circle's centre as it parts.
- The ring fades by angle about the cap's centre (`GlassBlob.ringFadeAngle`,
  55 degrees) to 0.34 of its strength (`pillRingCenterStrength`); the default
  stays the painter's horizontal gradient, so the tooltip comparisons are
  unchanged. The rim and glow are as they were (user).
- The caps take the joint fit: `pillCornerExponent` 2.04, `pillCapReach`
  1.10, `pillCapJunctionExponent` 2.24. The cap test now checks the nav
  pills' depths within 0.015 radii.
- The swell's speed reference scales with the folder's travel (fitted on a
  212 px flight; an 88 px pill made it 224 and the folder ~6% faster, which
  swelled it to +30.3% where the user approved +28.7%), so the swell is as
  before to the third decimal. The split-motion tests run on the 96 px pill.
- The "Search" placeholder shook for about a second after the split looked
  done (user). Two causes: the field's contents rode the wobble's recoil,
  which swings the glass's end 51.1 to 52.5 px and back (±0.1 px until
  1.4 s); and the field's own spring creeps onto its place from either side
  by thousandths of a px while the text sits a half device px in at 1.5
  (39 px), so it flipped a whole px as it crossed (0.81 s). The contents now
  follow the field's end without the recoil, on its resting place once within
  0.25 px of it (`shapes().contentX`, reached about 0.48 s in, while the field
  still glides). Filmed at 144 Hz, the text changed on 43 frames between 0.42
  and 0.9 s, the last at 0.81 s; now on 10, the last at 0.48 s. The glass
  still bounces. (A blur of a sliver against none, as the folder's bounce
  takes the progress just under 1, made no measurable difference.)

Checks: GlassBlobTest unchanged against the painter (0.899 / 9, 0.853 / 8;
0.424 / 12, 0.425 / 12), parity and glow pass; InteractionTest passes. Rig:
`grid-rig/navpill-glassblob-1`, `navpill-interaction-2`, `swellfilm-1` and
`swellfilm-5` (the opening at 144 Hz, before and after), the real Grid at
rest `navpill-grid-1` (88, glyphs on the caps), `navpill-grid-2` (88, 25 px
in) and `navpill-grid-3` (96, 27 px in) against `pillglass-final8`. Verified
live by the user.

### A hover glow (2026-11-25)

The user asked for a fainter version of the touch glow on hover. Hovering
the folder or search now lights the glass the same way at 0.5 of the press's
light (`GridStyle.pillHoverGlow`; 0.45 read a little faint): it comes up
under the pointer as it arrives, as a press's does, follows it, and fades
where it is as the pointer leaves (`TouchGlow.leave`: the release's fade
without its spread; spreading out on leave read as a click's ripple at the
hover's strength, or the light re-centring into the glass: user). It is a second glow in `glassblob.frag`
(`hoverCenter`, `hoverRadius`, `hoverStrength`, `hoverCapsule`); where both
light the glass the brighter shows (max, not sum), so a press looks as
before and the hover's light returns as the press's ripple fades. Moving
from search to the folder keeps one glow, following the pointer.

A probe sending real pointer events (`grid-rig/hoverprobe-3`) logs the
light coming up (0.94, 1.0), following the pointer, a press over it (the
press's light 1.0, released 0.81, 0.40, 0.17 …) and the leave (0.81, 0.40,
0.17, 0.07, 0 at its own radius; `hoverprobe-4`). Its first run found the leave's fade
stopping at 0.705: the hover clock's `to` was bound to the hover state, and
the state's change handler restarted the clock before that binding updated
(the press's 90 ms); the clock now always runs the release's length.
GlassBlobTest checks the hover glow on the GPU: +15 codes alone (0.5 of the
press's +30), nothing far off, and +30 with a press at the same place.
`InteractionTest` passes (`hover-interaction-1`). The folder, search and
the field's clear button show the default arrow cursor, as macOS's toolbar
buttons do, where they showed a pointing hand (user). Verified live by the
user.
