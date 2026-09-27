# Stacks settings

Started 2026-09-28 after the [Grid revamp](stacks-grid-revamp.md). Until now
every stack value was hard-coded or came from the dock's own settings, and the
resident helper kept the tooltip and plate settings it started with. This stage
gives the stacks their own settings group and a Stacks section in Settings. The
[product contract](stacks-plan.md#product-contract) is unchanged.

Status: slice 1 (plumbing) done, user-verified on package release 30
(2026-09-28). Slice 2 (the Stacks section and its Grid group) is next.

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
| `fan.bend` | 75 | 0–150 (provisional until slice 4's layout tests) | slice 4 |
| `new_pins.view` | `fan` | `fan`, `grid` | slice 4 |
| `new_pins.fan_limit` / `grid_limit` | 8 / 50 | 1–50 | slice 4 |
| `cache.preview_mib` | 64 | 16–4096 MiB (provisional) | slice 4 |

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

- The host builds the style from the config (`stacks::style`): the tooltip's
  `surfaces.tooltip` and the Grid panel's glass, `stacks.grid.glass` or else
  `surfaces.plate`. It remembers the style the running helper has
  (`SentStyle`) and adds `"style": {...}` to an `open` only when it differs.
  A new helper starts with none, so its first opening always carries one.
  Unchanged openings send nothing extra.
- The helper applies `message.style` on receipt (`shell.qml` `applyStyle`),
  before an opening can wait for the previous surface or be replaced by a newer
  one, so no style is lost. It sets `TooltipStyle.settings` and
  `PlateStyle.settings`, which every style property is bound to. Each part
  is sent whole.
- The hosted helper no longer takes `SURFBOARD_STACK_TOOLTIP` and
  `SURFBOARD_STACK_PLATE` from its environment. A standalone
  `launch.py` (no `--host`) still reads both from `config.json`, resolving the
  Grid's glass the same way.

Later slices add their groups to the same payload as they get consumers:
selection colour and thumbnails to the helper's style, video and cache limits
as arguments to the folder adapter on each request, the Fan's bend to its
layout.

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

## Notes for later slices

- **Cache.** The live cache holds 64 entries in 4.0 MB (mean preview 63 KB,
  largest 113 KB), so the 64-entry cap binds long before the 32 MiB budget.
  Two Grid folders (50 each) cannot both stay cached. A single size in MiB with
  the entry cap derived from it (about 64 KB per preview) fits the data.
  `PreviewCache.prune` stats every cached file, about 8 µs each (0.4 ms at
  64 files, 4.2 at 512, 18 at 2,048, 79 at 8,192; medians of 15 on a warm
  directory), and runs after every generated preview as well as at the end
  of each run. With a larger cache it should run once per run.
- **Frame colour.** `StackItem.frameColor` is white at 0.7; `ThumbnailSurface`'s
  own 0.3 default is always overridden.
- **Fan bend.** `FanLayout.js` derives the window width and inset from `bend`
  as plain script variables; they need to become bindable before a setting
  can drive them.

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
