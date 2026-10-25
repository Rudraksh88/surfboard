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

- Acting on several items was slice 2 (below): in slice 1, Enter with several
  selected did nothing, and the menu and a drag acted on the item under the
  pointer only.
- The marquee's look and the autoscroll speed are first values (Dolphin's
  curve); the feel is the user's to judge live.

## Live check — 2026-10-25

The user verified every slice 1 behaviour on pkgrel 61. Nits: the border was
too bright (0.7, now 0.5) and the marquee vanished abruptly on release (now it
fades out); pkgrel 62, committed as `226d92f`.

## Slice 2: acting on several items

- **Grid:** Enter with several marked emits `itemsActivated(uris)`; a right
  click on a marked item, `itemsMenuRequested(anchor, uris, position)`; a drag
  from one, `itemsDragRequested(uris, icons, previews)`; all in model order.
  On an unmarked item (or with one marked) the single-item signals stay, and
  the Fan never sends the new ones. The shell passes them to `FileActions`.
- **Native lists:** `showItemsMenu`, `openItems` and `startItemsDrag` take
  encoded URIs; one that is not a valid local target refuses the whole
  selection. The single-URL calls are the same paths with one item.
  `ItemLookup` (`stacks/native/itemlookup.*`) stats every URL at once
  asynchronously, under the menu's revision guard, and answers once with the
  items that still exist, in order: a file gone since the Grid listed it is
  left out of the menu, and with none left the menu says it could not show.
- **Menu for several:** one `buildMenu` for one item or several. Open opens
  them all (as Enter); KIO's Open With offers the apps common to them; Cut and
  Copy put every URL on the clipboard; Rename opens KIO's batch dialog; Move
  to Trash and Delete Permanently ask once for all; KDE service menus get the
  whole list; Copy To and Move To carry every URL; Properties opens KDE's
  dialog for a selection. A launcher's own actions and Paste are one item's.
  KIO lists the first launcher's actions after Open With whenever every item
  is a desktop file, so those copies are dropped for several launchers too.
  Add to Dock shows when every item is an installed launcher and sends them
  together (`pinRequested(uris)`; the helper's `pin` event carries `uris`,
  which `src/stacks.rs` reads, at most 50, still taking an older `uri`), so
  the dock pins them as one batch.
- **Opening several:** after the stack closes, more than five ask first with
  Dolphin's question ("Are you sure you want to open N items?", Open N Items
  or Cancel; `KMessageBox::createKMessageBox`, no exec). Launchers start their
  apps as a click does (KIO would open them as text, and an uninstalled one
  explains itself); the other files go to `KFileItemActions::
  runPreferredApplications`, as Dolphin opens a selection: each app gets every
  file it opens in one launch, so folders open together in the file manager
  and images in one viewer.
- **Drag of several:** every URL in the drag, with Dolphin's image
  (`stacks/native/dragpixmap.*`): a grid of up to 3, 4 or 5 a row at 32, 22
  or 16 px as the count passes 9 and 16, as many rows as columns at most, one
  pixel apart, laid out on whole device pixels; each cell is the item's cached
  preview (only ones of at most 256 px are decoded), fitted and centred, or
  its icon. The hot spot is the grid's top centre, as Dolphin's. The previews
  decode in parallel (`QtConcurrent`; icons are pixmaps and stay on the GUI
  thread): for 25 real cached previews, interleaved over 30 rounds in two
  runs on 20 cores, one after another took a median of 15.5 and 15.7 ms (IQR
  15.2-16.0) at drag start, in parallel 3.2 and 3.6 ms (IQR 3.0-4.5).
- **Evidence:** `fileactions_test.cpp` adds the menu over two files and a
  folder (its entries, no Paste with something to paste, Copy carrying all
  three, Properties for three), Delete Permanently removing exactly the
  selection after its question, a vanished item left out and all of them gone
  reported, a non-local target refusing the menu, opening and the drag;
  several installed launchers' Add to Dock (no launcher actions, both URIs)
  and none when one is renamed or not a launcher; the drag grid's layouts and
  image; a drag carrying every URL with the hot spot on top. Opening runs a
  fixture app for a test-only file type, which records each launch's files:
  two files reached it in one launch while a launcher among them started its
  own app, and six asked first, opened nothing on Cancel and arrived together
  on Open 6 Items. (KSycoca learns a type from its per-type file,
  `mime/<media>/<type>.xml`, not from the package Qt reads.) Rig
  `GridSelectionTest.qml` checks the Grid's new signals; in the real shell
  (`marqueeshot`, `RIG_OPEN=1`) a marquee over six Downloads items and Enter
  closed the stack and brought up the question.

## Live check of slice 2 — 2026-10-25

The user verified slice 2 on pkgrel 63 except for two points.

- **Several images or videos opened together show one.** Dolphin does the
  same: both hand every file to the preferred app in one launch
  (`runPreferredApplications`), and the user's apps take them all (`qview %U`,
  `mpv ... -- %U`): qView shows the first, mpv queues the rest as a playlist.
  Copy and Move to Dolphin or other apps carry every file. Left as Dolphin
  does it.
- **A drop of several launchers on the dock pinned one.** Not the Grid's
  drag (Dolphin received every file): any drop of several files on the dock
  pinned only the first, Dolphin's too. A real drag in the rig showed why:
  with files in a drop WebKit (2.52) keeps `text/uri-list` from the page
  (`DataTransfer::getDataForItem` filters `file:` URLs once
  `shouldSuppressGetAndSetDataToAvoidExposingFilePaths`), and the only path
  through is the `text/html` link it generates for the first file, which the
  frontend read. The page saw: types `text/uri-list`, `text/html`; uri-list
  `""`; html one `<a>` with the first URI; no files. Fix: `src/drop_files.rs`,
  a passive `DropControllerMotion` on the web view that reads the drag's own
  file list (`GDK_TYPE_FILE_LIST`) when it enters the dock; the frontend's
  drop then stands for that list when it holds every file the page saw
  (compared as paths), once; otherwise, a link or a list still being read, the
  page's URIs stand. Evidence: unit tests for the rule; in the rig (KWin with
  `KWIN_WAYLAND_NO_PERMISSION_CHECKS=1` and its fake-input protocol driving
  the pointer, `~/dev/surfboard-grid-rig/dropprobe/`), a Grid selection of
  three installed launchers dragged onto the debug dock pinned one before the
  fix and all three, in order, after it.

The user verified the drop fix on pkgrel 64; slices 1 and 2 committed as
`226d92f` and `33746f7`.

## Slice 3: a mixed drop pins what it can

- **Before:** `pinning::pin_targets` validated every target and refused the
  whole request at the first that could not be pinned, so a selection with
  one stray text file pinned none of its launchers or folders.
- **Now:** drops on the dock and a stack's Add to Dock go through
  `pin_available` (`pin_external` in `main.rs`): every target that can be
  pinned is, in order, and the rest come back refused, each with its reason.
  One notification ("Couldn't add to the Dock") names them, a line per
  reason, up to three files each and the rest counted (`refusal_notice`):
  "“a.txt” and “b.png”: only folders and apps can go in the Dock." A single
  refusal reads as before. `surfboard --pin` (D-Bus, also Dolphin's service
  menu) keeps the all-or-nothing `pin_targets`: a scripting call, which
  prints its error to the terminal. Both share `validate`, so the rules
  cannot drift apart.
- **Evidence:** unit tests for the split (a folder pinned, a text file and a
  missing path refused in order; the D-Bus path still refusing at the first;
  nothing saved when nothing could be pinned) and for the grouped notice. In
  the rig, a real drag of a Grid selection of three launchers and a text file
  onto the debug dock pinned the three, in order, and posted one notification:
  "“notes.txt”: only folders and apps can go in the Dock." (The probe first
  aimed beside the last tile, outside the dock's input region, which only a
  drop gap opened on the way in widens; it now aims at the last tile.)

The user verified slice 3 on pkgrel 65; multi-selection in the Grid is
complete.

## After slice 3: `surfboard --pin` pins what it can — 2026-10-26

Slice 3 left `surfboard --pin` all or nothing, printing its error to the
terminal. Dolphin's Add to Dock (service menu `surfboard-add.desktop`, shown
when every selected item is a desktop file) runs it with no terminal, so a
selection with one launcher that is not an installed app's (a renamed copy, an
uninstalled app) pinned nothing and said nothing. The user chose to make it
behave as a drop: the D-Bus endpoint gained `PinAvailable(as) -> (as, as,
a(ss))` beside the documented `Pin`, which stays all or nothing for direct
clients; `--pin` calls `PinAvailable`, prints `not pinned <target>: <reason>`
for each refusal and exits non-zero, and the dock posts the grouped
notification. Against a dock older than the method, the client falls back to
`Pin`. Placement is unchanged (appended at the end, the user's 2026-10-23
choice). Rig (`dropprobe/pinprobe.py`, debug dock on a disposable config):
`--pin` with Kate, a renamed Konsole copy and a text file pinned Kate, exited
1 with both refusals on stderr and posted one notification naming both;
`Pin` over gdbus with a text file and KCalc pinned nothing and posted
nothing; the new client against the installed package 65 dock fell back to
`Pin` and failed as before.

## Add to Dock on folders — 2026-10-26

A mix with a text file shows no Add to Dock in Dolphin or in the stack menu,
by design: KIO shows a service menu only when every selected item matches one
of its types (`KFileItemActions` `checkTypesMatch`: each item any-of the
`MimeType` list, items may match different entries), and the stack menu
offers it only when every item can be pinned; a mixed selection goes by drag.
Neither offered folders, which drops and `surfboard --pin` pin as stacks. The
user chose to add them:

- `packaging/surfboard-add.desktop` (and `scripts/install-desktop.sh`'s copy)
  declare `MimeType=application/x-desktop;inode/directory;`: launchers and
  folders, alone or together. Dolphin also offers service menus for folders on
  the empty-space menu, applied to the folder on view, so Add to Dock there
  pins the folder you are in (accepted by the user as useful).
- The stack menu offers Add to Dock when every selected item is a folder or an
  installed launcher (one launcher not installed still shows it disabled,
  saying why). Folders land where a stack's Add to Dock puts apps, before the
  dock's first separator.
- Evidence: `fileactions_test.cpp`, a folder alone (once: the service menu's
  copy is left out in the dock-hosted stack), a folder with an installed
  launcher (both URIs), none with a text file or a renamed launcher; and the
  packaged service menu itself under KIO's matching, from the test's own data
  home: shown for a launcher, a folder, both; not with a text file. The same
  test fails with the old `MimeType` (a folder alone got none).
