# Multi-selection in the Grid

Several items selected at once in the Grid, as in Dolphin: Ctrl and Shift
clicks, keys and a marquee dragged from empty space, then opened, shown in the
context menu or dragged out together. The stacks product contract had deferred
multi-selection ([stacks-plan.md](stacks-plan.md), "Product contract"); the
user asked for it on 2026-10-25.

## Decisions (user, 2026-10-25)

The user accepted every recommendation. Gestures were checked against
Dolphin's source (26.04.2: `kitemlistcontroller.cpp`,
`kitemlistselectionmanager.cpp`, `dolphincontextmenu.cpp`, `dolphinview.cpp`,
`kfileitemlistview.cpp`).

1. **Scope:** the Grid only. The Fan keeps opening on a single click.
2. **Gestures, as Dolphin:** Ctrl+click toggles an item; Shift+click selects
   the range from the anchor (the last plain or Ctrl click), keeping items
   picked with Ctrl before the range began. A marquee from empty space
   replaces the selection, Shift+marquee adds, Ctrl+marquee toggles what it
   covers. A plain press on a selected item keeps the whole selection (for a
   drag or the menu) and leaves only that item if the press ends as a click.
   A right press on an unselected item selects just it. Ctrl+A selects all;
   Shift with the arrows, Home and End extends the range. Not taken:
   Ctrl+arrows and Ctrl+Space (they need a keyboard cursor the Grid does not
   draw).
3. **Escape:** with two or more selected it clears the selection first, then
   the search, then closes the stack. With one selected it works as before.
4. **Opening:** Enter and the menu's Open act on the whole selection; a
   double click opens the item clicked (its first click already left only
   it). Opening more than 5 asks first, as Dolphin does.
5. **Menu for several items:** Open, KIO's Open With, Cut/Copy, Rename (KIO's
   batch dialog), Trash/Delete, KDE service menus, Copy To/Move To and
   Properties act on all of them. A launcher's own actions and Paste are for
   one item only. Add to Dock shows only when every selected item is an
   installed launcher, and pins them all.
6. **Drag:** dragging a selected item drags all of them, with Dolphin's grid
   of icons as the drag image. Dropped on the dock, a mix of pinnable and
   other files pins what it can and names the rest in one notification (today
   the dock refuses the whole drop at the first file it cannot pin).
7. **Lifetime:** items a search hides leave the selection (as Dolphin's
   filter), so nothing acts on items out of sight; so do trashed or deleted
   items; a new opening starts with none.
8. **Marquee:** starts only in the body (empty space, gaps, a cell's empty
   parts), drawn clipped to the visible rows, autoscrolls near and past their
   top and bottom edges. Its look follows the Selection colour.
9. **Header:** with two or more selected, the subtitle reads "N selected".

Slices, each stopping for the user's live check: (1) the rules, gestures,
marquee, highlight, Escape and subtitle; (2) the native side: menu, opening
with the confirmation, drag for several items; (3) the dock's partial pin of a
mixed drop.

## How it works

- **Rules:** `stacks/ui/Marks.js`, pure functions over a small state object,
  tested by `stacks/marks.test.cjs`. Everything is by item id, never by row,
  so it survives filtering and reordering. The marked set is `fixed` plus,
  while a range is anchored, every item from the anchor to the cursor; Shift
  moves the cursor and so the range, anything else folds the range into
  `fixed` first (Dolphin's anchored selection). A range of one item adds
  nothing, so a Ctrl+click anchors on an item it unmarks and a later
  Shift+click ranges from it, as in Dolphin. Naming: FolderSource's
  `selected`/`selectionReady` already mean the adapter's bounded pick of files
  and the scroll's overscroll is its "rubber band", hence `marked` and
  "marquee".
- **Grid:** `GridView.qml` keeps the state (`marks`), mirrors it in `marked`
  (ids in model order, reassigned on every change) and `markedSet` (the
  cells' lookup), and `currentId` (the cursor, for the keys). Cells read their
  id from the model (`required property var model`). `FilePointer` passes the
  press's modifiers and button and reports a click that ended without a drag
  (`selectClicked`), which collapses a set pressed without modifiers. A
  double click with Ctrl or Shift opens nothing: two quick Ctrl+clicks toggle
  an item twice (Dolphin would open it). Marks are pruned when a new
  selection of rows arrives and when the folder fails (the Grid's rows change
  only then, `FolderSource.incremental`).
- **Marquee:** `stacks/ui/Marquee.qml`, placed over the visible rows (which
  clip it) and fed by the plate's MouseArea. The rectangle lives in the rows'
  coordinates, so it stays on the items while they scroll, and its end is
  held to the visible rows: past an edge it stops there while autoscroll
  extends it. It touches an item through its thumbnail square or label rows
  (Dolphin's selection rectangle), not the cell's empty parts, and appears
  only past the drag threshold, so a click on empty space just clears.
  Autoscroll follows Dolphin's curve (`KItemListView::calculateAutoScrollingIncrement`:
  per 60 Hz tick 4 px plus depth² / 96 into a 64 px zone, at most 128 px,
  growing by at most 1 px a tick), here in px/s on the frame clock, and until
  it has scrolled once only scrolls the way the marquee is drawn. Each step
  lands on the device grid.
- **Look:** `GridStyle.marqueeFillOpacity` 0.2 and `marqueeBorderOpacity` 0.5
  in the Selection colour's hue (whatever its own opacity: System accent is
  opaque), `marqueeRadius` 4, a border of one whole device pixel rounded
  (2 px at 1.5). Released, it fades out in place over `marqueeFadeMs` (200,
  OutCubic); a new press during the fade ends it.
- **Escape:** `GridView` clears two or more marks before the search;
  `HeaderActions` does the same for Escape in the field (`itemsMarked`,
  `unmarkItems`), without taking focus from the field.

## Evidence

- `node --test stacks/marks.test.cjs`: 18 tests over the rules (toggle,
  ranges, the press on a marked set, the right button, keys, Ctrl+A, clear,
  pruning, the three marquee modes, hit testing, autoscroll).
- Rig `GridSelectionTest.qml` (`session-qmltest.sh`, QtTest mouse and key
  events with modifiers against `GridView` in headless KWin at 1.5, defaults
  and the user's tooltip settings): every gesture above, the cells'
  highlight, the subtitle, Escape in the Grid and in the field, Enter, search
  pruning, the marquee stopping at the rows' top edge, and autoscroll: held
  17 px below the window's last row for 1.2 s, the marquee scrolled 2702 px
  (2712 in the second run) and marked through item 40. The existing
  `InteractionTest.qml` passes unchanged.
- Capture of the real Grid on Downloads holding a marquee
  (`~/dev/surfboard-grid-rig/marqueeshot/`, patched copy driven by QtTest
  events): the rectangle over six items, all six highlighted, the header
  reading "6 selected".

## Limitations (slice 1)

- Acting on several items is slice 2: until then Enter with several selected
  does nothing, and the menu and a drag act on the item under the pointer
  only.
- The marquee's look and the autoscroll speed are first values (Dolphin's
  curve); the feel is the user's to judge live.

## Live check — 2026-10-25

The user verified every slice 1 behaviour on pkgrel 61. Nits: the border was
too bright (0.7, now 0.5) and the marquee vanished abruptly on release (now it
fades out); pkgrel 62.
