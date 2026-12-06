# Settings search

A search field in the Settings sidebar that finds settings fuzzily, after
macOS System Settings. Built 2026-12-05 from the handoff
`~/dev/surfboard-grid-rig/HANDOFF-settings-search.md` (references in its
`handoff-assets/`), package releases 165 to 185.

## Decisions (user, 2026-12-05)

1. **Placement:** under the wordmark, which stays. The section list moves
   from y 130 to y 160.
2. **Results:** while the field holds a query, a ranked list of settings
   takes the section list's place. Picking one opens its section, glides
   its row into view and flashes it. Clearing the field brings the sections
   back.
3. **Index:** a static index (`lib/settings-index.mjs`) of section names,
   group titles, row labels, hints and synonyms, with a drift test against
   the section files.
4. **Fuzziness:** subsequence matching with word-start and prefix bonuses.
   Words of four letters or more may also be one typo off, ranked below every
   clean match.
5. **Keys:** Ctrl+F and `/` focus the field. Escape clears it, then leaves
   for the section list. Down and Up move into and through the results;
   Return opens.
6. **Look:** with the dock's Glass outline style, the Grid header pill's
   glass (bell rim, ring, hover glow, touch glow and release ripple) without
   its lens or backdrop blur, since the window is blurred already. The caps
   follow the user's macOS 26 reference. With any other style, macOS's dark
   sidebar field as the reference shows it.

## Files

- `stacks/ui/settings/lib/settings-index.mjs`: the index. `SECTIONS` (the
  sidebar's order, labels and icons; `Sidebar.qml` reads it) and `GROUPS`
  (each section's groups and rows in page order). `entries()` flattens them,
  each with a lasting `id` (`section/group/label`).
- `stacks/ui/settings/lib/settings-search.mjs`: the matcher and ranking.
- `stacks/ui/settings/lib/search-target.mjs`: finds an entry's row on its
  open page.
- `stacks/ui/settings/SearchField.qml`, `SearchResults.qml`: the field and
  the results list. `Sidebar.qml` places them and handles `/`
  (`searchKey`); `SettingsWindow.qml` adds Ctrl+F and opens results.
  `SectionPane.qml` (`showEntry`) glides to the row and flashes it.
- Native module (shared with the stacks shell, since Quickshell refuses
  imports outside a shell's root): `GlassCapsule.qml` (the glassblob.frag
  uniforms; `surfaces/GlassBlob.qml` now sets the tooltip's glass on it),
  `TouchGlow.js` (moved from `stacks/ui/`) and `HeaderGlyph.qml` (moved from
  `stacks/ui/surfaces/`).
- `stacks/native/glassblob.frag`: `bellSpan`, off by default so the Grid
  pill is unchanged (offscreen render of four GlassBlob setups before and
  after: 0 pixels differ), puts glass-light's bell over each capsule's
  straight span. (A focus ring there, 165 to 167, went with the field's ring
  in 168.)
- `stacks/ui/settings/lib/press-bounce.mjs`: the field's grow bounce;
  `lib/glass-drag.mjs`: the glass pill's drag stretch; `lib/content-ride.mjs`:
  how the contents ride them.
- Tests: `stacks/settings-search.test.mjs` (matcher, ranking, the index
  against the section files, the target lookup) and
  `stacks/ui/settings/tests/tst_SettingsSearch.qml` (the field, results,
  keys and the flash in the real sidebar and pane). `tst_SettingsKeyboard`
  now walks one more Tab stop: the field comes first, as in macOS.

## Matching

Text is folded to plain lower-case words: accents and punctuation dropped,
`&` read as "and", "colour" and "grey" as the labels spell them. Each typed
word is scored against an entry's fields by tier, best first:

| Tier | Score | Example |
| --- | --- | --- |
| whole word | 100 | "rim" in Sharp rim intensity |
| word start | 90 | "inten" |
| inside a word (3+ letters) | 60 | "tens" |
| initials: runs that each start a word | 50 | "sr" |
| letters in order inside one word (3+) | 35 | "shrp" |
| one typo (4+ letters) | 20 | "magnifiaction" |

A single letter only starts a word. Hints, group names and section names
take only the first three tiers, so scattered letters in a long hint match
nothing. A small bonus inside each tier favours earlier words and fuller
prefixes. Fields are weighted: label 1, synonym 0.95, hint 0.55, group 0.5
and section 0.4.

A row matches only when one typed word hits its own fields (label,
synonyms, hint). Group and section names only narrow: "tooltip radius" finds
the tooltip's Body radius, but "tooltip" alone does not list every tooltip
row. The whole query starting the label adds 25, and naming it exactly adds
40. Equal scores keep page order. Results stop at 50.

Typos: a word that matches nothing cleanly anywhere in the index may match
one edit, swap or missing letter off, including against a word still being
typed (the prefix of its length ±1). So "hide" never brings up Sides, while
"magnifiaction" and "spna" still find Magnification and Edge span.

Cost: every keystroke scores all 195 entries on the UI thread, and QML's JS
engine runs this code 15 to 30 times slower than node. The first version
(a dynamic-programming subsequence, an edit-distance table and words split
per call) took up to 86 ms a keystroke in QML. Now each field's words are
split once per entry, initials are a short backtracking search, the one-typo
test is linear, and the typo pass reuses the clean pass. The worst query
measured in QML takes 7 ms ("edge spna"); most take 1 to 3 ms.

## Keeping the index in step

Add a row to `GROUPS` when a section gains one: its `label` exactly as the
page writes it, its `hint`, `synonyms` for words a person might type that the
label lacks, and `via` when another setting hides it. `via` lists the rows
that would reveal it, first one shown wins: hidden rows still come up, and
opening one flashes what would show it. Buttons take `find`, their text.
Rows written as expressions (a preset's name, a status line) are indexed by
what they are, and the drift test checks them against their source
(`advanced/Status` against `lib/diagnostics.mjs`).

`node --test stacks/settings-search.test.mjs` parses `sections/*.qml` (with
`PlateRows.qml` expanded per use, `blurRadius`/`radiusRow` honoured) and
fails when a group title or literal row label is on the page but not in the
index, or the other way round.

## Finding the row

`search-target.mjs` works on the live page. It looks up the group by title
(a `GroupBlock`, which exposes its `card`), then the first shown item in the
card whose `label`, or for buttons `text`, is the entry's. Failing that, it
tries the `via` rows in turn, and then falls back to the group's card. It
climbs from the hit to its row. `SectionPane.showEntry` forces the page's
positioners to lay out (inner columns first), maps the row into the scroll
content, glides it a third of the way down unless it already shows clear of
the fades, and flashes an accent wash with its edge twice over about 2 s.

## The pill

At x 15 and as wide as the rows (219). First 28 px tall, as macOS's dark
reference is at 2x (its rows 32, its field 28); that read thin (user, 167),
so now 32, the rows' height and whole device px at 1.5. It sits 16 px under
the wordmark's box (y 116) and 12 px over the list (y 160).

Its text is set so the capitals are centred (macOS sets them 0.25 pt low,
which read about a pixel low here: user, 167): the baseline is half the
height plus half the cap height, on a whole device px. Measured at 1.5: the
placeholder's "S" has 11.33 px above and below. The selection's highlight
is drawn by the field, centred on the pill (8 px above and below at 1.5):
Qt's own sits on the text's line box, which hangs below the capitals, and
read 0.72 px low; the clear button is 14 px rounded to an even number of
device px (14.67 at 1.5), which centres on the device grid where 14 px
(21 device px) sat 0.33 px low (user, 184). The `/` hint is centred by its
own ink (the slash runs from above the capitals to below the baseline, so on
the text's baseline it sat 1 px low), measured from the font at 1000 px and
placed unsnapped: the device grid's nearest rows left it a third of a px off
either way (user, 185). The magnifier's ink is
centred on the height and, across, on the section icons' centre line, 18 px
into the pill (user, 168; measured: both at 43.33 px in the sidebar). The
text starts at 30, macOS's gap after the magnifier.

Caps, fitted to the light macOS 26 reference (158 px tall) by tracing its
outline along rays from each cap centre and fitting glassblob.frag's
`capsuleDistance`: n 2.03, reach 1.18, junction 2.44, rms 0.0056 of the
radius. The Grid pill's 2.04 / 1.10 / 2.24 is 0.0058 off the same trace and
a circle 0.0065. The two caps differ by at most 0.003 of the radius, about
0.06 device px on this pill at 1.5.

Measured from the dark reference and matched (ours at 1.5, offscreen, in the
28 px field of release 165):

| | macOS | Surfboard |
| --- | --- | --- |
| magnifier ink | x 10 to 22.5, y 8.25 to 20.75 | x 9.7 to 22.3, y 8.0 to 21.3 |
| "Search" ink | x 29.0 to 70.0, y 9.25 to 19.25 | x 29.0 to 69.7, y 9.3 to 19.3 |
| placeholder | white 0.50 over the fill | white 0.49, SF Pro Text 13 |
| fill | white 0.22 over the sidebar | white 0.22 (0.13 from 167) |
| top/bottom rim over the fill | +61, +36, +13 … (0.5 pt rows) | +54, +30, +8 … (0.67 pt rows) |
| side ring | black at 0.63, gone within about 20° | 0.6, `ringFadeAngle` 20° |

The plain look is glassblob.frag's painter light (`bellRim` 0): its
vertical mask lights the top and bottom and fades out round the caps, as
macOS's rim does. Over Settings' sidebar, darker than macOS's, the measured
22 % fill read bright and washed out (user, 167): the fill is now 0.13 and
the light scaled back with it (rim 0.26 to 0.2, glow 0.04 to 0.03). Over a
near-black backdrop the side ring cannot show (black over 20 stays 20), so
judge it over a real desktop.

Since 168 both looks share one fill (user): the glass's white 0.1 brought
down to 0.08 while idle, lit to 0.12 with focus over 120 ms. That light is
the only focus sign; the accent focus ring is gone (user).

Glass takes `GridStyle`'s pill values: rim 0.8 / 0.24,
falloff 3.5, ring 0.75 / 0.4 / centre 0.34 / fade 55°. The glow reach is
scaled to this height (5 px for the Grid's 8 at 44), and so is the touch
glow's radius (13 for 20). The bell is glass-light's, over the straight span
from 0.55 where the caps begin (glass-light's 0.45, a little brighter at
the ends: user, 167) to 1.15, with the side rim at 0.70.

The magnifier and clear glyphs are the Grid's `HeaderGlyph` vectors. The
magnifier is drawn opaque in a layer on the device grid and faded as a whole
(0.55, glass 0.6), because its ring and handle are two strokes that Qt blends
separately where they meet. Before that its joint peaked at 218 against
macOS's 180.

A press grows the pill and lets it bounce back (user, 168), in both looks:
its scale springs towards 1.04 while held and back to 1 on release, on the
Grid pill's swell spring (450 / 19, damping ratio 0.45). A 60 to 100 ms tap
peaks at 1.028 to 1.041 (6 to 9 px wider), a held press at 1.048, and the
release undershoots to about 0.99. Uniform scale about the centre; the
frame clock runs only while it moves. A focus from Ctrl+F or `/` bounces as
an 80 ms tap does (user, 169).

Dragged with the button held, the glass pill (only the glass look) stretches
after iOS 26's Liquid Glass under a finger (user, 172;
`lib/glass-drag.mjs`, tested): the pointer's travel since the press, over the
room the window leaves that way (the press's distance to the window's edge,
measured at the press), pulls the glass through the swell spring (450 / 19)
to `reach (1 - (1 - u)^2)` at a share u of that room. It reaches at most
6.3 px across and 3.6 px down or up (the first try's 14 and 8 stretched into
the sidebar's edges; halved in 173, then 10 % less in 174: user), gives less
the further it is stretched, and comes to its reach smoothly as the pointer
reaches the window's edge, holding it past there (user, 181). Across, both
ways take the wider side's room: the pill sits by the window's left edge,
and its own room there (about 100 px) peaked a drag left within a step
(user, 182). Before 181 it
followed a rubber band of the drag alone (`c (1 - (1 + 3 k x / c)^-1/3)`,
k 0.5: tighter than Apple's in 174 and 175), which came near its reach
within some 200 px, well inside the window. From the pill, the right edge is
about 680 px away (so either way across), the top about 120 and the bottom
about 570. The capsule moves 0.4 of that follow and grows 0.6 of it on its
leading side, the other dimension giving up 0.35 of the growth. Let go, it
springs home past rest, so the stretch flips side for a wobble. The shader
draws the new capsule (caps stay caps), so nothing is scaled; the contents
ride the follow only. Dragging right to the window's edge: 3.8 px longer,
1.3 px thinner, 2.5 px over; halfway there 75 % of that.

The glass alone takes the bounce's scale and the drag's stretch; the
contents (magnifier, text, `/`, clear button) ride them through
`lib/content-ride.mjs` (tested): they follow while the pointer holds the
glass and on its way home after the release, but from the moment it first
reaches or passes rest, or comes within a quarter device px of it (for the
scale, a quarter px at the pill's ends), they stay at rest and leave the
spring's recoil and tail to the glass. Riding the tail moved the text and
the magnifier by fractions of a device px for many frames, resampled each
time, so they shook after the glass had all but settled (user, 179). The
Grid pill's contents keep out of its recoil the same way (SplitMotion.js
contentX). Glow centres map into the scaled glass, so the light stays under
the pointer.

While the field is empty and unfocused, its shortcut `/` shows in the
placeholder's style where the clear button appears, fading over 120 ms.

A press anywhere on the pill outside the text's line (the text input is 16 px
of the pill's 32; the magnifier, the ends) lands on a press area under the
text that focuses the field on the press and takes it. Before 171 such a
press reached the window's "a press on nothing takes focus from a text field"
handler first: a focused field lost its focus for the press, and its `/` and
unlit fill flashed under the bounce (user).

Hover and press glows run only in the glass look, on the same clocks as the
Grid pill's (`TouchGlow.js`). At the Grid pill's strength they read faint on
the sidebar (user, 176): a press adds white 0.2 (was 0.12) over a Gaussian of
18 px (was 13), visible 92 px across (was 61); the hover is 0.55 of it (was
0.5), 83 px across (was 52); a tap's ripple spreads to 199 px, 91 % of the
pill (was 129 px, 59 %), 155 ms after the release: the release runs 1.24 x
the Grid pill's time, so the ripple shows 516 ms instead of 416 (user, 177:
100 ms longer).

The two glows join by their 3-norm, `(touch^3 + hover^3)^(1/3)`
(glassblob.frag `glowBlend` 3), where the Grid pill takes the brighter
(`max`). Under a held hover, a click's ripple spreads wider and fainter than
the hover's glow, and where the two crossed `max` kinked from the hover's
steep slope to the ripple's shallow one (300 ms after a click: -0.82 to
-0.12 codes per px, 25 px out), a dark band travelling out with the ripple
(user, 178). The 3-norm bends there (-0.83, -0.65, -0.41, -0.24) and is
exact where either glow is alone or there is none. Release 178 used a
polynomial smooth max of width 0.3 instead, which adds a quarter of its
width where the two are equal, where neither glows included: the whole pill
sat 3.8 codes brighter while hovered and dropped in one frame as the hover's
fade ended (user's 120 fps video: a uniform drop of 3.9 at 4.14 s and
6.18 s; 183). The Grid pill renders pixel for pixel as before, glows
overlapping. The handlers (and the bounce's) sit on a
pass-through layer over the field (a hover handler and a passive point
handler), so the press still reaches the text or the clear button. The whole pill shows the text cursor,
except the clear button.

## Gotchas

- `stacks/ui/settings/qmldir` lists the shell's types, and Quickshell
  resolves only those: package release 165 shipped `SearchField` and
  `SearchResults` unlisted, and Settings failed to open ("SearchField is not
  a type", in the instance log under `/run/user/1000/quickshell/by-id/`).
  The QuickTest engine also finds unlisted files in the directory, so the QML
  tests passed. `settings-pages.test.mjs` now fails on an unlisted file, and
  `QT_QPA_PLATFORM=offscreen quickshell --path stacks/ui/settings/shell.qml`
  (with `build/stacks-native` on `QML_IMPORT_PATH`) prints "Configuration
  Loaded" once the shell loads. Fixed in 166.
- A `layer` with a ShaderEffect on an item sized by `anchors.fill`, inside
  a component under construction, crashed the QuickTest run with SIGSEGV in
  `QQuickShaderEffectSource::itemGeometryChanged` (Qt 6.12.0). Explicit
  `width`/`height` bindings avoid it; `SectionPane`'s faded column already
  used them.
- Offscreen renders of shaders work with `QT_QPA_PLATFORM=offscreen
  QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=opengl`. Without the last two the
  software backend draws effects blank. The stacks' `surfaces` load under
  the plain `qml` tool with `stacks/native/testqml` on `QML_IMPORT_PATH`
  (its Quickshell stub).
- Tab order: the field is the window's first Tab stop. Tests that count Tabs
  from nothing focused must count it.
- QML's `FontMetrics` has no `capHeight` (it reads undefined, and the text
  went to y 0), and `tightBoundingRect` is whole px (10 for SF Pro's 9.17 at
  13 px). `Style.searchCapHeight` measures "H" at 1000 px and scales it.
- The results list clips, so it reaches 4 px past its rows on every side:
  the highlighted row's 3 px focus ring was cut off at the list's edge
  (the results keep their ring; only the field's went).
  Two-line rows set both lines 2 device px lower than at first, so their
  capitals-to-last-baseline block sits 0.5 px above the row's centre, as a
  one-line row's (centred by its line box) does at 0.7.

## Open

- Live check at 1.5 on the real desktop, in both outline styles.
- At the minimum window height (520) the nine sections end 4 px above the
  status line.
- The Grid pill's split and swell have no counterpart in a lone field.
