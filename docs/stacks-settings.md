# Stacks settings

Started 2026-09-28 after the [Grid revamp](stacks-grid-revamp.md). Until now
every stack value was hard-coded or came from the dock's own settings, and the
resident helper kept the tooltip and plate settings it started with. This stage
gives the stacks their own settings group and a Stacks section in Settings. The
[product contract](stacks-plan.md#product-contract) is unchanged.

Status: done (2026-09-29). All four slices are user-verified: the plumbing on
package release 30, the Stacks section and its Grid group on 32 (with its
review fix), thumbnails and video previews on 33, and the Fan curve, new-folder
defaults and preview cache size on 34.

## Decisions (user, 2026-09-28)

1. A new **Stacks** section in the Settings sidebar, after Files and menus,
   with Grid, Thumbnails and Fan groups. Window previews stays about task
   thumbnails.
2. Settings: the Grid's glass and selection colour; thumbnail frame width,
   colour and radius and a shadow switch; video previews on or off and their
   size limit; a Fan bend slider; defaults for new folder pins; the preview
   cache size. On the cache the user asked for a larger default and an override
   up to a reasonable limit, or nearly anything with a warning.
3. Grid glass: a **Match dock plate** switch, on by default. Turning it off
   gives the Grid its own copy, starting from the plate's current values and
   edited with the same rows as Appearance → Dock plate, minus blur radius.
4. Selection colour: a pop-up with **White** (white at 0.2, today's look),
   **System accent** (the desktop's accent, opaque, as Dolphin selects) and
   **Custom** (colour and opacity).
5. Live application: the style travels with the next opening (below), with no
   helper restart.
6. Presets: the stacks group is part of `DockSettings`, so it takes part in
   presets, changed dots and group restores like every other group.

Staying internal, as the user tuned them: Grid fonts and row metrics (see the
FontMetrics note in the revamp's cosmetic pass), hover and selection strengths,
the scroll edge strips, the header pill's fill, ring and backdrop, and the
split and scroll physics. Individual effects get no switches of their own; a
global reduce-transparency switch is in the ROADMAP's far future.

## The settings group

`config.json` gains `stacks` (`src/config/stacks.rs`). Missing keys take
today's values, unknown enum values fall back to their defaults, and patches
reject unknown fields, as elsewhere in the config.

| key | default | range | used from |
|---|---|---|---|
| `grid.glass` | `null` (Match dock plate) | a full plate settings object | slice 2 |
| `grid.selection` | `white` | `white`, `system`, `custom` | slice 2 |
| `grid.selection_color` / `selection_opacity` | `#067CE2` / 1 | hex / 0–1 (Custom only) | slice 2 |
| `thumbnails.frame_width` | 2 | 0–6, half pixels | slice 3 |
| `thumbnails.frame_color` / `frame_opacity` | `#FFFFFF` / 0.7 | hex / 0–1 | slice 3 |
| `thumbnails.corner_radius` | 0 | 0–16, half pixels | slice 3 |
| `thumbnails.shadow` | on | | slice 3 |
| `video.enabled` | on | | slice 3 |
| `video.max_source_mb` | 500 | 1–100000 MB, `null` for no limit | slice 3 |
| `fan.bend` | 75 | 0–150 (layout-tested across the range) | slice 4 |
| `new_pins.view` | `fan` | `fan`, `grid` | slice 4 |
| `new_pins.fan_limit` / `grid_limit` | 8 / 50 | 1–50 | slice 4 |
| `new_pins.sort` | `modified` | `name`, `added`, `modified`, `created`, `kind` | [sorting](stacks-sorting.md), 2026-10-21 |
| `cache.preview_mib` | 64 | 16–4096 MiB, about 16 previews per MiB | slice 4 |

Leaving Match dock plate copies the plate into `grid.glass` in the same patch,
so nothing changes until a value is edited; returning to it drops the copy. The
copy exists only while it is used, so a hidden leftover can never light a
changed dot. Glass fields in a patch apply only to an own copy.

Settings commands: `stackspreview` and `stackscommit` carry a sparse patch
(`{"grid":{"match_plate":false}}`, `{"video":{"max_source_mb":null}}`);
`resetstacks` restores one group (`grid`, `thumbnails`, `video`, `fan`,
`new_pins`, `cache`) or `all` from the active preset's baseline. The frontend's
`changedSections` has a `stacks` entry for the sidebar dot (the section itself
is slice 2).

## Delivering the style

A stack cannot be open while someone uses Settings: Settings takes keyboard
focus, and losing focus closes the stack. Restyling an open stack in place is
therefore never visible; what matters is that the next opening wears the new
values. So the style rides on the next `open`:

- The host builds the style from the config (`stack_style::style`): the
  tooltip's `surfaces.tooltip`, the Grid panel's glass (`stacks.grid.glass` or
  else `surfaces.plate`) and the Grid's selection fill resolved to a colour and
  opacity (`grid`, see [Selection colour](#selection-colour)). It remembers
  the style the running helper has (`SentStyle`) and adds `"style": {...}`
  to an `open` only when it differs.
  A new helper starts with none, so its first opening always carries one.
  Unchanged openings send nothing extra.
- The helper applies `message.style` on receipt (`shell.qml` `applyStyle`),
  before an opening can wait for the previous surface or be replaced by a newer
  one, so no style is lost. It sets `TooltipStyle.settings`,
  `PlateStyle.settings` and `GridStyle.settings`, which every style property is
  bound to. Each part is sent whole.
- The hosted helper no longer takes `SURFBOARD_STACK_TOOLTIP` and
  `SURFBOARD_STACK_PLATE` from its environment. A standalone
  `launch.py` (no `--host`) still reads both from `config.json`, resolving the
  Grid's glass the same way.

The style also carries `thumbnails` (frame width, colour, opacity, radius,
shadow) for `ThumbnailStyle`, and `video` (`enabled`, `max_source_bytes`, null
for no limit), which the helper hands to the folder adapter on each request
(`--no-video-previews`, `--video-limit` in bytes, 0 for none), `fan` (`bend`)
for `FanStyle`, and `cache` (`preview_mib`), which reaches the adapter as
`--cache-mib`. New-pin defaults stay in the host: the view is stored on a pin
when it is created, and the counts are what an opening's "Default" limit
resolves to, pushed to the dock page for the folder menu's "Default (n)".

### Selection colour

The host resolves the choice before sending it: White is white at 0.2, Custom
is the chosen colour and opacity, and System accent is Plasma's
`[General] AccentColor` from `kdeglobals`, opaque, falling back to the colour
scheme's `[Colors:Selection] BackgroundNormal` and then Breeze's `#3DAEE9`.
It reads `kdeglobals` for every opening while System accent is chosen (about
6 µs), so a new accent reaches the next opening. The helper cannot ask Qt: its
palette is not KDE's (in the rig, window `#3d3d3e` and highlight `#737373`
against the scheme's `24,24,24`). On this machine the accent is `#686B6F`
(104,107,111), while the colour scheme's selection, which Dolphin paints with,
is 80,82,84.

Selected label text (and the search field's selected text) stays white unless
the fill is light: relative luminance times opacity above 0.45 turns it black
at 0.85, so a Custom white or yellow selection stays readable.

## Slices

Each stops for the user's live review and ships as a package.

1. Plumbing, no new UI: the settings group, its commands and presets, and the
   style delivery. On its own it lets tooltip and plate edits reach the stacks
   without a helper restart.
2. The Stacks section and its Grid group: Match dock plate and the glass rows,
   the selection colour (including how the helper learns the system accent).
3. Thumbnails group: frame, radius, shadow switch (off drops the MultiEffect
   layer), video previews and their size limit.
4. Fan bend (layout tests across the range, window width included), new-pin
   defaults and the cache size.

## Findings that shaped the slices

- **Cache.** The live cache holds 64 entries in 4.0 MB (mean preview 63 KB,
  largest 113 KB), so the 64-entry cap binds long before the 32 MiB budget.
  Two Grid folders (50 each) cannot both stay cached. A single size in MiB with
  the entry cap derived from it (about 64 KB per preview) fits the data.
  `PreviewCache.prune` stats every cached file, about 8 µs each (0.4 ms at
  64 files, 4.2 at 512, 18 at 2,048, 79 at 8,192; medians of 15 on a warm
  directory), and ran after every generated preview as well as at the end
  of each run; since slice 4 it runs once per run.
- **Frame colour.** `StackItem.frameColor` is white at 0.7; `ThumbnailSurface`'s
  own 0.3 default is always overridden.
- **Fan bend.** `FanLayout.js` derived the window width and inset from `bend`
  as plain script variables, which bindings cannot follow; since slice 4 its
  functions take the bend.

## Progress

### Slice 1: plumbing — 2026-09-28

Accepted live by the user on package release 30: tooltip and plate edits
reach the next opening without a helper restart.


- `src/config/stacks.rs`: the group above with normalization, sparse patches,
  group restores and `grid_glass`. `PlateShapeSettings::apply_patch` now holds
  the plate's patch logic (moved unchanged out of `SurfaceSettings`), so the
  Grid's own glass reuses it. `Config` and `DockSettings` carry `stacks`,
  so presets save, load and export it; old preset files without it take the
  defaults.
- Bridge `StacksPreview`, `StacksCommit`, `ResetStacks`; `main.rs` handlers
  update the config and the Settings snapshot (and persist on commit, reset and
  window close), nothing else.
- Style delivery as described above (`src/stacks.rs`, `shell.qml`,
  `TooltipStyle.qml`, `PlateStyle.qml`, `launch.py`).

Cost, as the user required live settings to cost nothing measurable:

- Unchanged openings send no style and run the same helper path as before.
- The host builds and compares the style in about 5 µs per opening (release
  build, 20,000 iterations, three runs: 4.90, 5.37, 4.97 µs).
- Applying a changed style in a hidden helper takes 0.025 ms, bindings
  included (200 alternating styles, three runs, headless KWin).
- Reopening the Grid on one resident helper, open request to `shown`, with a
  changed style (alternating two plates) against none, interleaved, two runs of
  n = 20 each on 30 files in the headless KWin: medians 347.6 against 336.6 ms,
  then 346.4 against 346.1 ms (ranges 315–449 against 314–481). The two runs
  without a style differ by 10 ms, so no cost shows above that noise. A changed
  style makes the Grid panel repaint its body texture once, at the next
  opening, as it already does on its first opening and on any size change.
- First openings of a fresh helper with and without a style: medians 331.7
  and 342.5 ms (n = 20 each, ranges 311–449 and 312–451).

Validation: Rust 157 + 10 + 10 (new: defaults and hand-edited values, the Match
dock plate copy, strict sparse patches, group restores, stable names, command
parsing, style composition, change-only sending), frontend 161 (new
`changedSections` case) and the production build, Python 34 (four opt-in
skips), Node 39, CTest 6/6, `--dump-settings-snapshot` showing `stacks` in the
config and the baseline. In the headless KWin: all four hosted tests with two
outputs (the new `test_shell_style` runs `ShellStyleTest.qml` on the production
shell: an opening's style reaches the Grid plate, its blur threshold and the
tooltip; an opening without a style keeps the last one; a waiting opening's
style applies on receipt, replacing only its own parts; the transferred Fan's
threshold follows the tooltip), `InteractionTest` in both variants,
`GlassBlobTest` unchanged (0.424 / 0.899), and a standalone Grid on Downloads
through `launch.py`, publishing the plate's 0.30 threshold.

**Rig fix.** The headless KWin took logind's lock state from the user's
display session: with the user's session locked, the rig started on the lock
screen, so test clients got no keyboard focus and stacks never finished
closing (an export of unchanged `4baa4e9` failed the same way). The rig's
`run.sh` now starts KWin with `--no-lockscreen`.

### Slice 2: the Stacks section and its Grid group — 2026-09-28

- Settings → **Stacks** (after Files and menus, `Folders` icon) with a Grid
  group: **Selection color** (White, System accent, Custom; Custom adds a
  colour and an opacity row), **Match dock plate**, and, when that is off, the
  Grid panel's glass rows. One restore button returns the group to the preset's
  baseline. The glass rows are Appearance → Dock plate's, moved into
  `PlateRows.svelte` and shared; the Grid's copy leaves out blur radius and
  speaks of the Grid panel. Its changed dots compare against the baseline's own
  glass, or the plate it matched (`lib/stack-settings.js`).
- The host resolves the selection colour (`src/stack_style.rs`, which now also
  holds the style and change tracking from `stacks.rs`); `GridStyle` takes it
  and the contrast rule above; the search field's selected text follows.

Validation: Rust 159 + 10 + 10 (new: selection resolution, `kdeglobals`
parsing, KConfig colours), frontend 164 (new `stack-settings` cases) and the
production build (its three accessibility warnings predate this), Python 34
(four opt-in skips), Node 39, CTest 6/6. Headless Settings: Appearance renders
pixel-identical before and after the row extraction (1000 × 3400 capture of
the whole section); real pointer clicks in the Stacks section send
`stackscommit` `{"grid":{"selection":"custom"}}` from the pop-up and
`{"grid":{"match_plate":false}}` from the switch, a glass stepper previews and
commits `{"grid":{"glass":{"radius":36.5}}}`, and the restore sends
`resetstacks` `grid`. Headless KWin: `ShellStyleTest` now also checks the
selection colour's delivery and persistence and the dark text on a light fill;
all four hosted tests with two outputs; `InteractionTest` in both variants. A
production Grid on Downloads opened with the style the host would send,
two items selected by real arrow keys: its own glass (tint `#0A2A4A` at 0.55,
radius 40) with the mockup blue publishes a 0.55 blur threshold; the plate's
glass with the system accent publishes 0.30. Captures in the rig's
`st24-styleshot` run.

**Review fix (package release 32).** Live on release 31, the user found that
Squircle character did nothing with the Dual outline and that Side emphasis,
Top & bottom and Corner reach seemed to do nothing with Glass. The Grid panel
is painted by the port of the *tooltip's* painter (`tooltippaint.cpp`), which
differs from the dock plate's (`src/bin/surfboard-plate.rs`) in two places:
it draws Dual corners as circles whatever `k` is (the tooltip only uses `k`
for Glass), and it clamps the dark ring's side stop,
`(radius × reach + width) / panel width`, to at least 0.05 where the plate
clamps to 0.005. At the Grid's 1040 px every reach lands under 0.05 (at most
0.031), so reach changed nothing. Measured at render level before the fix:
Dual `k` 0.55 against 0.95 and reach 0 against 1 each differed by 0 levels.

`tooltip::Paint::plateRules` (`TooltipSurface.plateRules`, set by
`PlatePanel`) follows the plate's rules in both places; pills keep the
tooltip's, pixel for pixel (the existing pill tests pass unchanged, and new
cases pin that without the flag both renders stay identical). With it, in the
headless KWin on the user's live plate values, Dual corners follow `k`
(680 pixels in the corner differ between 0.55 and 0.95, none along the edge)
and reach changes about 2,000 ring pixels round the corners.

Side emphasis and Top & bottom did apply on release 31: they only act on the
0.64 px dark ring along the top and bottom edges, which the composited Grid
shows changing by 25 to 32 levels on average (up to 70 to 90) against the
user's values. The left and right edges keep the full ring either way (they
are the emphasised sides), so on a large panel the change is a hairline.

Validation: CTest 6/6 (`tooltipsurface` 13 cases, three new: Dual corners
follow `k` only under plate rules, reach shapes the ring at the Grid's width
only under plate rules, and the Glass panel elsewhere is unchanged),
`InteractionTest` and `GlassBlobTest` in both variants (0.424 / 0.899), all
four hosted tests with two outputs. Rig runs `st27-ring` and `st28-dual`.

### Slice 3: thumbnails and video previews — 2026-09-28

- Settings → Stacks gains **Thumbnails** (Frame width 0–6 px in half pixels,
  Frame color, Frame opacity, Corner radius 0–16 px, Drop shadow) and **Video
  previews** (the switch, and a Size limit pop-up: 100 MB to 10 GB or No limit;
  a limit set by hand shows as itself). Each group has its own restore.
- The helper's new `ThumbnailStyle` feeds `StackItem` in both views. Frames and
  rounding apply to photos (filmstrips keep their rails); the shadow switch
  drops the thumbnail's effect layer (`layer.enabled`), so with shadows off the
  frame draws directly, its coverage evaluated at the target resolution as
  before.
- Video previews reach the adapter per request: `folder.py
  --no-video-previews` skips videos, `--video-limit` replaces the 500 MB
  constant (`PreviewCache(max_video_bytes=)`, `extract_frame(max_bytes=)`,
  None for no limit). Either keeps cached previews off screen as the limit
  always did. Because the Grid keeps an unchanged file's preview across
  refreshes, `FolderSource` drops video previews it holds whenever either
  setting changes, and the adapter sends back the ones still allowed.

Validation: Rust 160 + 10 + 10 (the payload's thumbnails and video bytes),
frontend 165 (size-limit options and round trips) and the production build,
Python 37 (four opt-in skips; new: a custom and no limit on the cache and the
extractor, an off or limited adapter skipping videos, cached ones included),
Node 39, CTest 6/6, `SourceTest` offscreen (turning video off drops only video
previews, a new limit drops them too, the adapter command carries both).
Headless Settings: every new control sends its patch through real clicks
(`{"thumbnails":{"shadow":false}}`, a frame width stepper's preview and
commit, `{"video":{"max_source_mb":null}}` for No limit,
`{"video":{"enabled":false}}`), and the restores send `resetstacks`
`thumbnails` and `video`. Headless KWin: `ShellStyleTest` (a test-owned
StackItem loses its shadow layer and takes the frame, a style without the
shadow brings the defaults back, the adapter command gets the video settings,
and they persist across openings), all four hosted tests with two outputs,
`InteractionTest` in both variants. Real Fan and Grid on a disposable folder
of symlinks into Downloads (four images, three videos of 0.17, 0.83 and
97.5 MB): a 4 px orange frame at radius 10 without shadows on photos in both
views with filmstrips unchanged; video previews off delivers only the four
images; a 1 MB limit keeps the 97.5 MB video on its icon though its preview is
cached. Rig run `st34-thumbs`.

### Slice 4: Fan curve, new folders and the preview cache — 2026-09-28

- **Fan curve** (0–150 px, 75 by default): `FanLayout.js`'s functions take the
  bend (`offset`, `angle`, `originX`, `maximumLabelWidth`, `windowWidth`,
  `heightForSlots`, `itemLimit`), fed by the new `FanStyle`. The window keeps
  its label room at every curve, and the layout test caught the one geometry
  problem the old fixed padding had: past about bend 85 the top row's longest
  filename rose above the window (12 px at 100, 50 px at 150). The top padding
  now grows with the curve, `max(64, ⌈(46 + label) sin θ + 16 cos θ − 30⌉)`
  with θ the top row's tilt, so up to about 85 the Fan is exactly as before
  (the accepted 75 included) and stronger curves get a taller window, which
  can show one row fewer on a short screen.
- **New folders:** the view a folder pinned from now on opens as (stored on
  the pin when it is Grid; a pin without settings already opens as Fan), and
  what "Default" means for Fan and Grid (8 and 50 unless changed), which the
  host resolves on each opening and the dock page shows in the folder menu as
  "Default (n)". A folder's own View as and Maximum items still win.
  Since 2026-10-21 also the order (Sorted by, stored on the pin with the
  view; [stacks sorting](stacks-sorting.md)).
- **Preview cache:** a size in MiB (32 MiB to 4 GiB in the pop-up, 64 by
  default), about 16 previews per MiB: the default keeps about 1,024 previews
  against 64 before, and its bytes budget doubles to 64 MiB.
  `PreviewCache.with_budget`, `folder.py --cache-mib`. Pruning now runs once
  per adapter run, after its previews; before, every generated preview pruned.
  A cold Grid that generates 50 previews used to prune 50 times at about
  0.4 ms (64 files); it now prunes once, about 9 ms at 1,024 files, off screen
  and after the previews are out. The footnote says larger caches tidy longer.

Validation: Rust 162 + 10 + 10 (new: the default view stored on new folder
pins and only on them, "Default" following the configured counts, the
payload's fan and cache), frontend 167 (the folder menu's configured
"Default", cache sizes) and the production build, Python 39 (four opt-in
skips; new: a MiB budget bounds count and bytes, the adapter prunes once with
its budget; the eviction tests now prune as the adapter does), Node 40 (Fan
clipping across 0–150 at every width and through motion, rows normal to the
curve at every bend, the default curve unchanged, constant label room),
CTest 6/6, `SourceTest` offscreen. Headless Settings: the curve stepper, the
Opens as pop-up, a Fan items stepper and the cache pop-up send their patches
through real clicks, and the three restores send `resetstacks` `fan`,
`new_pins` and `cache`. Headless KWin: `ShellStyleTest` (the curve and the
cache budget arrive and persist), all four hosted tests with two outputs,
`InteractionTest` in both variants, and real Fans on a disposable folder of
symlinks at bends 0, 75 and 150 (bottom row on the same anchor, the top
filename inside the window at 150; rig run `st38-bend`).

### Nits after the stage — 2026-09-29

- The Outline style choices for the Tooltip and the Grid panel show the
  user's photographs of a Dual and a Glass pill (`assets/outline-dual.webp`,
  `outline-glass.webp`: cropped round the pill to the 120 × 68 thumbnail and
  exported at 3x, 5.2 and 4.7 KB); the dock plate keeps its drawn
  plate-with-icons thumbnails (pixel-identical in a before/after capture).
- The Tooltip's Outline style row said "Outline drawn around the dock plate",
  copied from the plate's; it now speaks of the tooltip.
- The Stacks sidebar item uses the user's stacks glyph (`StacksIcon.svelte`,
  three bars fanning up, which the user refined by hand).
