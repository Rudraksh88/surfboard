# Folder pin name and icon

Added 2026-10-23 (ROADMAP: desktop apps in stacks, slice 4; user request
the same day: "Pinned folders show the default directory icon from the icon
pack. Allow setting a custom icon and name for folder pins just like regular
dock pins."). A folder pin now has Rename… and Change Icon… as app pins do,
and its default icon is the one Dolphin shows for that folder.

Status: package release 57, verified live by the user on 2026-10-23.

## Decisions (user, 2026-10-23)

1. The custom name shows wherever the pin's name does (dock tooltip, the
   folder menu's header) and as the Grid's title. The Grid subtitle's path
   mode still shows the real path.
2. The default icon is what Dolphin shows, picked as KIO picks it, not the
   theme's plain folder. Reset Icon returns to it.
3. The Fan's overflow pill names the file manager Open in File Manager
   launches ("*N* More in Finder" on the user's machine), not a hard-coded
   "Dolphin". Since 2026-11-23 the folder menu's item names it too ("Open in
   Finder"), resolved by the host each time a folder menu opens; with no
   default file manager it stays "Open in File Manager".

Kept as they were: the open folder's tile still crossfades to the close
arrow, whatever its icon; the menu, dialog and stored overrides are the app
pins' own.

## How it works

- **Default presentation** (`src/folder_icon.rs`, `derived_presentation` in
  `main.rs`): a pin's name and icon without overrides, its app's or its
  folder's. For a folder: its name, and the icon KIO's `KFileItem::iconName`
  would pick:
  1. the folder's own `.directory` (Dolphin's folder properties): `Icon`, or
     `EmptyIcon` while nothing else is in it; `./name` relative to the folder;
     skipped when the folder reports size 0, as KIO avoids mounting autofs
     points;
  2. a special folder's icon (`KIOPrivate::iconForStandardPath`): Templates,
     Public, Music, Videos, Pictures, the temporary folder, Downloads, then
     Documents, Desktop and Home, a later one winning where paths coincide;
     the locations are the XDG user directories, else Qt's defaults in the
     home folder;
  3. the theme's `folder`, which is also what shows when the picked icon
     cannot be drawn.

  `send_pins`, the edit dialog (its placeholder name and default preview) and
  saving (a name equal to the default clears the override) all use it, so the
  three cannot disagree.
- **Menu** (`menu-spec.js`, `folder-menu.js`): the app pins' presentation
  items (Rename…, Change Icon…, Reset Name, Reload Icon for a file icon, Reset
  Icon) sit above Unpin. Their actions were already generic.
- **Stack**: the open request carries `title` when the pin has a custom name
  and `file_manager`, the folder handler's name as the dock's resolver names
  that app. GridHeader shows the title, else the folder's name; the Fan's pill
  reads "*N* More in *file manager*" ("File Manager" without one).

## Evidence

- Rig (`stackpin/` `RIG_SCENARIO=folders`: the real debug dock with the
  user's icon theme, pins on `~/Downloads`, a folder whose `.directory` says
  `folder-red`, and one renamed "Inbox"). Run `sp-f3`: Downloads showed
  Zephyr's Downloads folder (the user's `~/Downloads/.directory` names
  `folder_downloads`, which Zephyr has), the second folder the red one, Inbox
  the plain folder. Run `sp-f4`: the Inbox Grid's title read "Inbox"; the Fan
  on Downloads read "10265 More in Finder".
- Findings on the way: the user's `org.kde.dolphin.desktop` says `Name=Finder`
  but still `Name[en_US]=Dolphin`; GIO's name follows the locale (Dolphin),
  the dock's resolver shows Finder, so the pill takes the resolver's (`sp-f3`,
  through GIO, read "More in Dolphin"). With a disposable data home the rig lost the
  user's icon theme and showed letter tiles (`sp-f2`); with Breeze, which has
  no `folder_downloads`, Downloads fell back to the plain folder (`sp-f1`).
- Tests: `folder_icon.rs` (`.directory` icons, the empty icon, relative and
  absolute files; special folders ranked as KIO ranks them),
  `folder_presentation_tests` (a folder pin's default name and icon, its edit
  dialog with and without a custom name), the folder menu's items. Checks:
  `cargo test`, frontend tests and build, node tests, CTest 7/7, `SourceTest`,
  rig InteractionTest, GlassBlobTest and the hosted test.

Not checked headless: the edit dialog on screen for a folder pin, and the
dock tooltip with a custom name. Those are the user's live check.

## Limits

- An icon theme switch or a `.directory` edit shows on the dock's next pin
  update, as app icons do.
- The "Couldn't open *folder*" notification (no file manager installed) still
  names the folder, not the pin.
