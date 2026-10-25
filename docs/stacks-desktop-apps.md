# Desktop apps in stacks

Added 2026-10-21: a desktop entry file (`*.desktop`) in a stacked folder
shows as the app it launches, with that app's name and icon, and a click starts
the app. Before this, a launcher was a plain file named
`org.kde.dolphin.desktop`, and a click opened it as text in the default
handler for `application/x-desktop` (on this machine, `rhun`).

Status: slice 1 (parse, show, sort, filter, launch) is done: package release
49, verified live by the user on 2026-10-22. That check found the helper
hanging after some launches; package release 50 fixes it
([after the live check](#after-the-live-check--2026-10-22)), verified live too.
Launcher icons are cached on disk, as previews are, in package release 51
([icon cache](#launcher-icon-cache--2026-10-22)), verified live by the user on
2026-10-23.
Slice 2 (Desktop Actions and Add to Dock in a launcher's menu) is package
release 52, verified live by the user on 2026-10-23; release 53 moves its
refusals to system notifications
([launcher menu extras](#launcher-menu-extras--2026-10-23)). Slice 3 (the
Not installed state) is package release 56, verified live by the user on
2026-10-23 ([not installed](#not-installed--2026-10-23)).

## Decisions (user, 2026-10-21)

1. **Trust:** follow KDE. A launcher in an application or autostart folder,
   with the executable bit, or owned by root starts at once. Any other shows
   KIO's own warning first. KIO 6.27's dialog is titled "Warning", says "This
   will start the program: … If you do not trust this program, click Cancel",
   and offers Continue (which sets the executable bit, then runs) and Cancel.
2. **Launches run in the helper**, through KIO, as file opens already do. The
   host's companion can't show the trust prompt (no widgets) and has no window
   to mint an activation token from the click.
3. **Extras, after the core:** the entry's Desktop Actions in its menu, Add
   to Dock (menu and drag), and a Not installed state for a missing
   `TryExec`. No Applications stack for now.
4. **The Grid's second line** reads "Application" (or "Web link"), so Sort
   by Kind groups apps the way the labels read.

Defaults the user did not change: `NoDisplay` entries show like any other,
because the key hides an entry from menus, not from folders. `Type=Service`
and `Directory` entries stay plain files. Apps have no size row in the Grid.
Running indicators are noted and not built.

## How it works

- **Adapter** (`stacks/folder/src/desktop.rs`): reads the `[Desktop Entry]`
  group the way KConfig does. Lines are trimmed. A value for the UI locale wins
  over the plain one, and language_TERRITORY wins over language whatever the
  order (KEntryMap). `C` counts as `en_US`, a repeated key keeps its last
  value, `Key[$e]` options are allowed and `Key[$d]` deletes. `\s \t \n \r \\`
  and `\xNN` are undone. The locale is `QLocale().name()` as Qt picks it:
  `LC_ALL`, else `LC_MESSAGES`, else `LANG`, unless the first `LANGUAGE`
  entry contradicts it. What the entry becomes follows KIO's
  `OpenUrlJob::handleDesktopFiles`:
  - `Type=Application` with a command and not `Hidden`: an **application**
    (`Hidden` makes KService drop the command, and KIO then opens the file as
    text);
  - `Type=Link` with a URL: a **link**, labelled "Web link" for http(s) and
    "Link" otherwise;
  - anything else (no `Type`, Service, Directory, unreadable, over 1 MiB):
    a plain file.

  Without a `Name`, the name is the file name up to its last dot, as KService
  makes one up. Files count as launchers by name, `*.desktop` or `*.kdelnk` in
  any case: the `application/x-desktop` globs, matched by name as the Grid's
  kind label is.
- **Selection** (`select.rs`): an entry's title is its app's name, or else
  its file name. Type-to-filter and Sort by Name use the title, as Finder does
  for `.app` bundles. Sort by Kind ranks an app under its label. Every tie
  ends on the file name, so two launchers of one app still order totally.
  Launchers are read during the scan only when the query or the sort needs
  their names; under a date sort only the selected ones are read, so date ties
  among launchers go by file name. Each read is three syscalls: `openat`
  relative to the open folder (as the scan's `statx`), one `read` sized from
  that stat, `close`. Parsing stops at the group after `[Desktop Entry]`,
  because the action groups hold most of a file's translations.
- **Items** keep the file's `uri`, `path` and `id`. `name` becomes the app's
  name, and every row gains `app` (`application`, `link` or empty),
  `app_kind` (the Grid's label) and `app_icon` (the `Icon` value).
- **UI:** `StackItem.appIcon` shows a theme icon through `Quickshell.iconPath`,
  or an absolute path as a file URL. A missing icon reads as
  `application-x-executable`. Apps get no preview frame, because the adapter
  makes no previews for them. The Grid's kind line is `app_kind`, with
  `MimeIcons.description` for everything else. Drags carry the app's icon.
- **Launch** (`FileActions::applicationFor`, used by a click and by the
  menu's Open): an `application/x-desktop` regular file whose type is
  Application and which has a command becomes
  `KIO::ApplicationLauncherJob(KService(file))` with the default UI delegate,
  which ActionLifetime tracks. Everything else goes through `OpenUrlJob` as
  before, so links open their URL, and Open With still offers the text
  editors. `setRunExecutables` is not used, because it would also run scripts
  and binaries.

## Evidence

**Parity with KDE** (scratch tools linking KF6Service, not kept): 404 real
launchers (`/usr/share/applications` 337, `~/.local/share/applications` 55,
`~/Desktop` 9, `~/Downloads` 3). Against `KService(path)` and
`KDesktopFile`:

- kind (application, link or plain) and name: 0 differences under `en_US`,
  `de_DE`, `fr_FR`, `pt_BR`, `sr_RS@latin`, `zh_CN`, `en_GB`, `C` and
  `LANG=en_US LANGUAGE=de`. Between 98 and 197 names per locale differ from
  the `en_US` ones, so localization was exercised.
- 393 applications, 1 web link and 10 plain files. The plain ones are
  entries without a command (kded6, baloorunner, …), Plasma service menus and
  `dpp.desktop` (`Type=Service`).
- icon: 3 differences, all explained. Spotify, VLC and Zed Dev name a
  `TryExec` that is not installed, so KService marks them invalid and stops
  reading before `Icon`. `KDesktopFile::readIcon`, which Dolphin shows, agrees
  with the adapter. These three are slice 3's Not installed case.

**Selection cost** (interleaved runs as in [sorting](stacks-sorting.md), 80
rounds, medians of `elapsed_ms`, `--limit 50 --no-previews`, release builds
of HEAD vs this change):

| folder / sort | before | after |
|---|---|---|
| Downloads (10,217 entries, 3 launchers), Modified | 12.9 ms | 13.0 ms |
| Downloads, Name | 13.3 ms | 13.2 ms |
| Downloads, Kind | 17.7 ms | 18.0 ms |
| Downloads, Modified + query `e` | 18.5 ms | 18.2 ms |
| 362 launchers only, Modified | 0.85 ms | 1.04 ms |
| 362 launchers only, Name | 1.07 ms | 2.71 ms |
| 362 launchers only, Kind | 2.55 ms | 4.18 ms |
| 362 launchers only, Modified + query `e` | 1.04 ms | 2.71 ms |

Downloads stays within its noise (interquartile ranges about 3 ms wide). A
folder made only of launchers pays about 4.5 µs per launcher when every one
is read: about 2 µs parsing (mostly finding line ends) and the rest the three
syscalls. Reading through `std::fs::read` with full paths and parsing every
group cost +2.2 ms before.

**Launch** (`FileActions::open` from a scratch program linking the real
native module, offscreen, on a disposable folder):

- a launcher with the executable bit ran in
  `app.slice/app-trusted@….service`, its own systemd unit, not a child of
  the caller;
- one without it showed KIO's Warning dialog (Continue / Cancel). Cancel ran
  nothing and left the mode at 644.

**Rig** (headless KWin, real helper, disposable folder of copied launchers:
`da-grid-name-1`, `da-grid-kind-1`, `da-fan-name-1`): app names and icons
showed in both views, including VLC's absolute icon path with spaces. Kind
lines read Application and Web link, with no size row. `broken.desktop` (no
command) and `dpp.desktop` stayed "Desktop entry" files. Name and Kind
orders were as above.

**Tests:** the adapter's tests cover kinds, localized names, escapes, the
locale from the environment, file names, and filtering and sorting by app
name. They also check that a bounded selection with launchers whose names
repeat equals a full sort, and that unreadable launchers and folders named
`*.desktop` stay plain. `fileactions-test` checks which entries launch
(decided only, nothing is run). CTest 6/6, `SourceTest`, InteractionTest and
GlassBlobTest in the rig (`da-interaction-3`, `da-glassblob-1`), and the
hosted test (`da-hosted-1`).

That the launched app takes focus was verified only by the user, live on
2026-10-22. The headless rig has no input devices to give KWin an activation
serial, and its private D-Bus has no systemd user manager.

## After the live check — 2026-10-22

**Bug: a stack sometimes would not open (or close).** The folder tile turned
into the close arrow, nothing opened, and after eight seconds the dock said
"Stacks helper did not finish opening within eight seconds" (twice; twice
more "…closing within three seconds"). Each time, a launch from a stack had
finished after the stack hid. In two cases that was a D-Bus-activated app
(Celluloid, Showtime), whose job ends when the activation call returns. In
the other two, the user answered the untrusted-launcher prompt (`zen.desktop`
copied into Downloads).

The cause was Qt's quit lock. Quickshell turns off quit-on-last-window-closed,
but KJobs hold `QEventLoopLocker`s, and Qt quits an app whose last locker goes
while it shows no window. The resident helper's event loop ended. Its
teardown then hung in `QQmlEngine::~QQmlEngine` → `deleteChildren` →
`QThread::wait`, so the process lived on without answering. The host's
deadline dropped it and started another. Evidence:

- The user's session held four stuck `quickshell` helpers, one per timeout in
  the journal. Each main thread sat in `futex_do_wait`, and the Wayland event,
  GPU driver and QML threads were gone. The live helper had all of them.
- In the rig (`launchprobe/`: a patched UI copy activates a named item, KWin
  scripting closes the Warning dialog, `ptracer.so` lets eu-stack attach),
  answering the prompt after the stack hid made the next opening stall
  (`lp-cancel-1`), with the stack above. The prompt left open never
  reproduced it (`lp-untrusted-1`).

Fix: `ActionLifetime` turns the quit lock off
(`QCoreApplication::setQuitLockEnabled(false)`), since the helper quits only
through `FileActions::finished`. `fileactions-test` checks it. In
`lp-cancel-2` the same run opened four more times and the helper exited
cleanly when its input closed. Any KIO job ending after the stack hid could
do this before, for example opening a file whose handler is D-Bus-activated;
launchers made it common. The earlier closing timeout on 2026-10-21 02:40
came from the screen locker engaging mid-close, not from this.

## Launcher icon cache — 2026-10-22

The live check's nit: launcher icons decoded again on every opening. Fan and
Grid destroy their items when they close, and Qt's pixmap cache keeps only
about 2 MB of images nothing references (eight 256 px icons), which previews
share. In the rig, on a folder of 67 launchers (Grid, 46 icons, 29 distinct;
`launchprobe/`, run `lp-icons-1`), no icon was ready when its item appeared,
on any opening: they arrived at a median of 153 to 192 ms and at most 281 to
386 ms later. The user asked for caching like the file thumbnails', which
also catches icon pack changes, `.desktop` edits and Menu Editor changes.

**Decisions (user):** a launcher follows its own file. A Menu Editor edit
shows where it changes that file (a stack on `~/.local/share/applications`,
for example), and a symlink into `/usr/share/applications` keeps the system
entry, as Dolphin shows it and KIO launches it.

**How it works** (`stacks/native/appicons.{h,cpp}`, the `AppIcons` QML
singleton):

- On the GUI thread, `source(icon, 256)` resolves the icon to a file: an
  absolute path as written, a theme name through `KIconLoader::iconPath`
  (1.4–2.5 ms for 62 names once warm, 22.5 ms cold). The cache key hashes
  that file's path, modification time and size, the size drawn, and (for a
  theme that follows the color scheme) the scheme's style sheet. A hit
  returns the PNG's URL.
- A miss queues a draw on two low-priority worker threads: QImageReader as
  Qt's Image decodes with a sourceSize (vectors fill the box, rasters only
  shrink), a temporary file renamed into place. Until the PNG exists, a theme
  icon shows through the icon theme (Quickshell's provider, KIconEngine) and
  an absolute icon as its own file, so nothing looks different once the cache
  takes over. An icon that cannot be drawn is not retried in that helper.
- KDE recolors a theme's SVGs when the theme sets `FollowsColorScheme`
  (Breeze, Papirus and several of the user's themes do). The worker applies
  the same rewrite (`KIconLoaderPrivate::processSvg`: the
  `current-color-scheme` style replaced by `KIconColors`' style sheet for the
  palette, `.svgz` through KCompressionDevice).
- Entries are about 22 KB at 256 px, in `$XDG_CACHE_HOME/surfboard/stack-icons`
  (beside the previews; next to `--cache` when one is given). At most 512
  are kept, the least recently used dropped (an entry's time is renewed at
  most daily), and temporaries a killed helper left are swept after an hour.
- IconKeeper still holds the decoded icons it saw last in memory, so a reopen
  inside one helper needs no decode at all; the disk cache covers the rest
  (more icons than it holds, and the first opening after a restart).

What invalidates an entry: a `.desktop` edit that changes `Icon` (the adapter
re-reads launchers on every opening), an icon theme switch (KIconLoader
reloads on KDE's `iconChanged` signal; the resolved file differs), a theme
upgrade or an icon file replaced in place (time and size), and another color
scheme. Old entries age out.

**Evidence:**

- Costs, 62 icon names of the user's launchers, Zephyr theme: decoding the
  originals at 256 took 289 ms (4.7 ms each); `QIcon::fromTheme().pixmap`
  214 ms; the cached PNGs 33.5 ms (0.55 ms each, 1.35 MB). Uncompressed PNGs
  decode in 21 ms but take ten times the space; 192 px would blur the Grid on
  a 2x output.
- Fidelity: the cached icons against KIconEngine's pixmaps under the user's
  platform theme, centred on its square canvas: 38 of 38 theme icons match
  (mean channel difference under 1.5). Before the recoloring two symbolic
  ones (`system-search`, `update-low`) kept their built-in dark color.
- Rig, the same 46 icons, medians and maxima after each item appeared:

  | | opening 1 | opening 2 | openings 3–5 |
  |---|---|---|---|
  | before (`lp-icons-1`) | 192 / 386 ms | 153 / 281 ms | 165–187 / 288–306 ms |
  | empty cache, first ever (`lp-icons-3a`) | 216 / 551 ms | 20 / 36 ms | ready at once |
  | new helper, warm cache (`lp-icons-3b`) | 41 / 61 ms | ready at once | ready at once |

  The first-ever 551 ms came from the cache's drawing competing with the
  decode on screen; its workers now run at low priority.
- Icon theme switch in a running helper (`lp-theme-1`, Zephyr to Papirus with
  Plasma's `plasma-changeicons`, the rig's config restored afterwards): the
  opening right after showed the 15 changed theme icons through the theme
  while their entries were drawn; the next came all from the cache, 20 theme
  icons on new entries and two (`helium-browser`, `rhun`, in neither theme)
  on their old hicolor ones.
- `appicons-test`: an absolute icon cached and a replaced file missing its old
  entry, another size another entry, vector and raster sizing, a theme name
  through a disposable theme, the color scheme's colors and another scheme
  another entry (the same SVG by path is drawn as it is), missing and
  undecodable icons, pruning.

## Limitations

- A bare-language locale (`LANG=de`) reads as `de`, where Qt fills in `de_DE`;
  a `Name[de_DE]` is then missed in favour of `Name[de]`.
- A repeated `[Desktop Entry]` group after other groups is ignored (KConfig
  merges it); desktop files keep one.
- A launcher is read on each opening and not cached: 4.5 µs each, measured
  above. Its icon's first opening ever decodes it from the theme while the
  cache entry is drawn.
- An icon added to a theme without a theme switch or upgrade resolves only
  when KIconLoader looks again (a new helper); the cache follows what it
  resolves.
- A launcher without `TryExec` whose `Exec` program is gone (the user's
  `zeditor.desktop`) reads as an application; its click fails with a
  notification ([not installed](#not-installed--2026-10-23)).

## Launcher menu extras — 2026-10-23

Slice 2: a launcher's right-click menu in a stack lists the entry's Desktop
Actions and offers Add to Dock. Dragging a launcher onto the dock pins it as
any drop does.

**Decisions (user, 2026-10-23):**

1. Add to Dock only for a launcher whose file name is an installed app's
   desktop id, the dock's rule for drops and `surfboard --pin`. Others show it
   disabled, with the reason on hover. A copy of an installed launcher pins the
   installed app.
2. Already in the dock: still offered; the dock flashes that tile, as for a
   drop.
3. A refusal is reported, from the menu and from drops (drops failed
   silently before): first in the dock's notice pill, then (after the live
   check) as a system notification. Since 2026-10-25 a drop of several files
   pins what it can and names the rest in one notification
   ([stacks-grid-multiselect.md](stacks-grid-multiselect.md), slice 3).
4. From the menu, the app lands before the dock's first separator, or at the
   end without one. Trash is not special: on the user's dock it is their own
   `trash.desktop`, after the separator.
5. Links get no Add to Dock.
6. The stack closes after Add to Dock and after a drop onto the dock, as after
   any accepted action or drop.

**What the menu had already** (found while building it): KIO 6.27's
`insertOpenWithActionsTo` appends a desktop file's actions after Open With,
where Dolphin shows them. It lists every one (NoDisplay, commandless and
repeated ones too) and runs them with a `KDialogJobUiDelegate`, which carries
no untrusted-program handler: for an untrusted launcher its item fails with
"You are not authorized to execute this file." The package's Dolphin service
menu (`surfboard-add.desktop`, `surfboard --pin %U`) also showed Add to Dock in
stacks; it appends after the last pin (after Trash on the user's dock) and
says nothing when it fails.

**How it works:**

- **Actions** (`FileActions::buildMenu`): for an application launcher
  (`applicationFor`), `launcherActions` lists KService's actions without
  separators, NoDisplay or commandless ones, each name once. They come first,
  then a separator and Open. Each runs `ApplicationLauncherJob(KServiceAction)`
  with the default delegate, as Open does: KIO keeps the launcher's entry path
  for its actions, so the same trust check applies. `dropKioLauncherActions`
  removes KIO's copies after Open With, but only when what KIO appended
  matches `KDesktopFile::actions()` exactly; any other layout keeps them.
- **Add to Dock** goes in the Open group when `pinnable` is set (the hosted
  shell sets it). It is enabled when `KService::serviceByMenuId(file name)`
  finds an installed app: KService's menu id is GIO's desktop id, which the
  dock pins by. Disabled, it shows its reason on hover through an event filter
  that shows that item's tooltip only. While `pinnable`, the stack's menu
  leaves out the service menu's action (`addToDock`).
- **Request:** `pinRequested(uri)` (the encoded file URI) → `shell.qml` sends
  `{event: "pin", uri}` → the host's reader of helper events calls the pin
  callback `Stacks` was built with (not tied to an opening token) →
  `pin_external` in `main.rs` → `pinning::pin_targets` at
  `pinning::menu_position` → the new pin list, then `pinResult(already)` in
  the frontend, which flashes a pinned app's tile. Drops share
  `pin_external`.
- **Refusals:** `PinError` keeps the target and the reason. Its `Display` is
  the D-Bus and CLI text (`"<target>": <reason>`); `notice()` is the body of
  the notification `notify::error` posts, `“<file name>”: <reason>.` with the
  name cut at 60 characters, under the summary "Couldn't add to the Dock".
  The reasons read in both places: "only folders and apps can go in the
  Dock", "no installed app has this file name", "not a valid app launcher",
  "not a regular file", "the file cannot be read (…)".
- **Notifications** (`src/notify.rs`): the freedesktop `Notify` call that
  `notify-send` makes, sent through GIO on the session bus without waiting,
  so libnotify is not a dependency. App name Surfboard, icon `surfboard`, hint
  `desktop-entry=surfboard` (Plasma's per-app notification settings) and
  `transient` (it pops up and stays out of the history, as the pill did).
- **Dragging out of a stack** is unchanged: a `QDrag` with `text/uri-list`, as
  Dolphin's drags, which the dock takes as a pin drop.

**Evidence:**

- Offscreen probe (a scratch program linking the real module, not kept; run
  `ap-1`, disposable folder): the menu reads New Window, separator, Open,
  "Open with rhun", Open With, Add to Dock (disabled: not installed), then the
  file actions; one New Window, no service-menu Add to Dock. A launcher with
  the executable bit ran the action in
  `app.slice/app-trusted@….service`. Without it, KIO's Warning dialog came
  first; Cancel ran nothing and left the mode at 644. KIO's own item on the
  untrusted launcher, run the way KIO runs it: error 100, "You are not
  authorized to execute this file."
- Rig (`stackpin/`: the real debug dock on a disposable config, a patched UI
  copy sending Add to Dock for a named file after each `shown`, synthetic DOM
  drops; run `sp-3`): Konsole went in before the separator and the stack
  closed; Dolphin, already pinned, flashed its tile; a renamed copy showed
  "“renamed-konsole.desktop”: no installed app has this file name."; a dropped
  `notes.txt` showed "“notes.txt”: only folders and apps can go in the Dock.";
  a dropped launcher from a folder with a space in its name was added where it
  was dropped; `pins.json` held the result. Both notices fit the pill (the
  route before release 53).
- Tests: `fileactions-test` (`launcherActionsAsKdeListsThem`;
  `launcherMenuOffersActionsAndAddToDock`, which needs CTest's own XDG data
  and cache directories for its installed fixture and skips without them),
  `pinning.rs` (placement, notice and error text). Checks: `cargo test`,
  frontend tests and build, node tests, CTest 7/7, `SourceTest`, rig
  InteractionTest (after the known first-key flake), GlassBlobTest and the
  hosted test.

Not verified headless: dragging a launcher out of a stack onto the dock (the
rig has no input devices to start a Wayland drag), the menu on screen (the rig
refuses grabbing popups) and focus after a launched action. Those are the
user's live check.

**Limits:**

- The helper's installed check reads KSycoca; the host decides with GIO. They
  can disagree for a moment after an install, before KSycoca rebuilds; the
  host's refusal then shows as a notification.
- Dolphin's own Add to Dock (the service menu, `surfboard --pin`) still
  appends at the end. Since 2026-10-26 it and the stack menu also take
  folders ([stacks-grid-multiselect.md](stacks-grid-multiselect.md)). The user keeps it so: a planned "fix pins in place"
  feature will change how pins move. It no longer fails silently: since
  2026-10-26 it pins what it can and names the rest in a notification
  ([stacks-grid-multiselect.md](stacks-grid-multiselect.md), after slice 3).
- Removing KIO's copies depends on KIO 6.27's menu layout. If it changes,
  the actions show twice rather than anything else going missing.

### After the live check — 2026-10-23

The user verified release 52 live ("absolutely on point") and asked for two
things: keep `surfboard --pin` as it is, and report refusals through system
notifications rather than the dock's pill, as the rest of the system does.

**Release 53:** refusals go through `notify::error` (above); the frontend's
`dropResult` and `pinResult` lost their notice argument, and the pill stays
for the dock's other messages. Rig `sp-5` (`stackpin/` with `notifyd.py`, a
stand-in notification server on the rig's bus that logs each call): the
renamed launcher and the dropped `notes.txt` each posted one notification
(app Surfboard, icon `surfboard`, summary "Couldn't add to the Dock", the
reason in the body, `desktop-entry` and `transient` hints); the pill stayed
empty; placement, flash and drops as in `sp-3`.

**Reported: an earlier failed launch opening with a later one.** KeePassXC,
launched from a Fan, failed at a missing shared library. Later, New Incognito
Window from Brave's launcher menu opened Brave, and KeePassXC opened with it.
The user journal shows two unrelated events:

- 02:43:39: the stack's launch, `app-org.keepassxc.KeePassXC@….service`,
  exited with status 127 and its unit failed. Nothing of it remained.
  (`/usr/bin/keepassxc` 2.8.0-1 still needs `Qt_6.12`; the system holds Qt
  6.11.1.)
- 02:45:58: the KeePassXC AppImage in Downloads ran once and installed its
  own `org.keepassxc.KeePassXC.desktop` in `~/.local/share/applications`.
  KeePassXC then wrote Brave's native messaging manifest for KeePassXC-Browser
  with the AppImage as its `path`.
- 03:34:49: the stack started Brave (`Started Brave - Web Browser`). At
  03:34:55 Brave's own process started the AppImage with the argument
  `chrome-extension://oboonakemofpalcgghocfoadofidjkkk/` (the extension's
  native messaging host), and the AppImage ran the full KeePassXC rather than
  `keepassxc-proxy`.

So the browser extension opened KeePassXC, not the stack; any Brave start
would. Not a Surfboard bug.

## Not installed — 2026-10-23

Slice 3: a launcher whose app is not installed (Spotify, VLC and Zed Dev on
the user's machine, all with a `TryExec` naming a missing program) is dimmed,
labelled "Not installed", and a click explains why instead of failing. Before,
it looked like any app and a click tried the launch: KService reads `Exec`
before it checks `TryExec`, so KIO ran into "Could not find the program".

**Decisions (user, 2026-10-23):**

1. KDE's rule only: `TryExec` names a program that is not found
   (`KDesktopFile::tryExec`). Checking `Exec`'s first word as well would catch
   `zeditor.desktop`, but would have to guess at `env`, Flatpak and
   D-Bus-activated entries (it would flag `org.kde.kiod6`, which works).
2. Shown dimmed, never hidden; no setting.
3. The Fan dims the icon and keeps the name pill; the Grid's second line
   carries "Not installed".
4. A click posts a notification and leaves the stack open, since nothing
   launched.

**How it works:**

- **Adapter** (`desktop.rs`): `TryExec` is read with the other keys, for
  applications only, plainly as KDesktopFile reads it (no `~` or `$HOME`).
  `Programs` answers as `QStandardPaths::findExecutable` does: an absolute
  path must be an executable file, any other name is looked up in each `PATH`
  directory; answers are kept for the selection. An application whose program
  is not found becomes `Kind::NotInstalled`: `app` reads `not-installed`,
  `app_kind` (the Grid's line, and what Sort by Kind ranks by) "Not
  installed". Launchers are read when they are already read (Name and Kind
  sorts, a query, the selected ones), so the lookup adds no reads.
- **UI**: `StackItem.missing` draws the icon at 45 % opacity; the Fan and the
  Grid set it from `app`.
- **Click and menu** (`FileActions`): `missingProgram(path)` repeats KDE's
  check for an application launcher. `open` then posts "*App* isn't
  installed" with the missing program ("Install the app, or remove this
  launcher.") through the dock's notifications, and emits no
  `actionAccepted`, so the stack stays open. The menu's Open does the same
  and is marked to keep the stack open. The menu has no Desktop Actions for
  such a launcher (KService stops parsing at `TryExec`), and Add to Dock is
  disabled with "*App* isn't installed, so it can't be added to the Dock."
- **Dock**: pinning refuses a launcher whose `TryExec` program is missing,
  wherever it sits: "“spotify.desktop”: its program, spotify, isn't
  installed." Before, the applications-folder fallback (for KDE-edited files
  GIO cannot parse) would have pinned Spotify dragged from a stack on
  `~/.local/share/applications`.

**Evidence:**

- Rig (`session-grid.sh`, a folder of copies of the user's Spotify, VLC and
  Zed Dev launchers with Kate and Konsole, Sort by Kind; runs `ni-grid-1`,
  `ni-fan-1`): the Grid read Kate and Konsole "Application", then Spotify,
  VLC and Zed Devel "Not installed", dimmed; the Fan dimmed the same three
  with their name pills unchanged.
- Offscreen probe on the real module (`ap-3`): opening a copy of the user's
  `spotify.desktop` posted "Spotify isn't installed" / "Its program, spotify,
  isn't on this system. …" and launched nothing.
- Cost (release builds of HEAD and this change, 80 interleaved rounds,
  medians of `elapsed_ms`, `--limit 50 --no-previews`):

  | folder / sort | before | after |
  |---|---|---|
  | `/usr/share/applications` (339 launchers, 20 with `TryExec`), Kind | 4.33 ms | 4.38 ms |
  | same, Name | 2.88 ms | 2.96 ms |
  | same, Modified | 1.33 ms | 1.39 ms |
  | `~/.local/share/applications` (59, 13 with `TryExec`), Kind | 2.37 ms | 2.43 ms |
  | same, Name | 0.94 ms | 1.00 ms |
  | same, Modified | 0.85 ms | 0.90 ms |

  Every difference sits inside the interquartile ranges (about 0.2 ms wide).
- Tests: the adapter's (`Programs` as QStandardPaths finds programs, `TryExec`
  for applications only, a not-installed launcher's fields and its own Sort
  by Kind group, and in the bounded-equals-full sort check),
  `fileactions-test` `launchersWhoseProgramIsMissingExplain` (the check, the
  click's notification without `actionAccepted`, the menu without actions,
  Open keeping the stack, Add to Dock's reason), `pinning.rs` (the refusal).
  Checks: `cargo test`, frontend tests, node tests, CTest 7/7, `SourceTest`,
  rig InteractionTest, GlassBlobTest and the hosted test.

**Limits:**

- Installing the app shows on the next opening; uninstalling it the same.
- A launcher without `TryExec` whose program is gone is not caught (decision
  1); its click fails with "Couldn't open *App*".
- `TryExec` values that need KConfig's `[$e]` expansion are looked up as
  written.
