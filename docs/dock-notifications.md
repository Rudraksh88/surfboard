# Dock messages as system notifications

Added 2026-10-23 (ROADMAP: desktop apps in stacks, slice 5, taken ahead of
slices 3 and 4). Every message from the dock and its helpers that the user
should see is a desktop notification, as errors elsewhere on the desktop are.
Before, some showed in a pill over the dock or inside a stack, KIO's errors in
stacks were message boxes, and a launch from a dock tile that failed said
nothing at all: the click did nothing.

Status: package release 54 was checked live by the user on 2026-10-23
("fantastic"), with one change asked for: repeats stack (below). Release 55
has it, and moves an unreadable `pins.json` aside.

## Decisions (user, 2026-10-23)

1. The freedesktop `Notify` call that `notify-send` makes (refused pins moved
   first, in release 53).
2. KIO's *error* boxes from stack actions become notifications. Its questions
   (the trust prompt, overwrite and rename conflicts, delete confirmations)
   stay dialogs.
3. Settings keeps its inline notices (preset import and export): feedback in
   a window the user is looking at stays in that window. The edit dialog keeps
   its own inline errors for the same reason.
4. Every failure posts its own notification. A failure of something the
   user just did is transient (it pops up, Plasma keeps no history of it); a
   failure they may not see happen stays in the history. (Release 54 replaced
   the last notification of the same kind instead; in the live check a second
   Spotify click updated the one still on screen without a new popup, which
   reads as a silent failure.)
6. An unreadable `pins.json` is moved aside before the dock starts without
   pins, so the next save cannot overwrite it.
5. Detecting an app that starts and dies at once (exit 127 from a missing
   library, as KeePassXC did) is a follow-up, logged in ROADMAP: KIO counts
   such a launch as started. Done as slice 6
   ([record](launch-early-exit.md)).

Defaults the user did not change: the stacks helper sends its messages to the
dock, which posts them (one identity, one place for repeats); a stack's
content states ("Unavailable", "This folder is empty", "No matching files")
stay in the stack, since they describe what it shows; `surfboard --pin`
prints to its terminal, and since 2026-10-26 also posts its refusals (Dolphin's
Add to Dock runs it with no terminal); internal diagnostics stay in the
journal.

## What posts what

| Source | Summary | Kind |
|---|---|---|
| Add to Dock from a stack or Dolphin (`surfboard --pin`), a drop on the dock, refused | Couldn't add to the Dock | action |
| Launch from a dock tile (via `surfboard-klauncher`) | Couldn't open *App* | action |
| `surfboard-klauncher` missing or unreachable | Couldn't open *App* | action |
| An app from a dock tile or a stack launcher exits non-zero within 10 s ([slice 6](launch-early-exit.md)) | *App* quit right after it started | action |
| Open a folder pin without a file manager entry, GIO fails | Couldn't open *folder* | action |
| Stacks helper: start, readiness, open or close deadline | Folder stack failed | action |
| Stack menu on a file that is gone, service-menu errors | Couldn't show the menu / Folder stack action failed | action |
| KIO job error or warning in a stack (launch, copy, trash, paste) | Couldn't open *App* (*Action*) / Folder stack action failed | action |
| Rename, icon or stack setting from the dock's menus | Couldn't change the pin's name or icon (and two others) | action |
| Menu or dialog helper missing or unreachable | Couldn't show the menu / Couldn't open the dialog | action |
| Restart Surfboard (dock menu or Settings): `systemctl` fails | Couldn't restart Surfboard | action |
| Quit Dock (dock menu): `systemctl` fails | Couldn't quit Surfboard | action |
| Saving `pins.json` fails | Couldn't save the Dock's pins | action |
| `pins.json` unreadable at startup (moved aside) | The Dock's pins couldn't be read | background |
| Window previews switch off for the session | Window previews are off | background |

The body carries the reason: KIO's error string, the helper's, or the file
and the reason for a refused pin. A drop, a stack's Add to Dock or `surfboard
--pin` (D-Bus `PinAvailable`) of several files pins what it can and posts one
notification for the rest, a line per reason naming up to three files and
counting the others (`pinning::refusal_notice`). The documented D-Bus `Pin`
method stays all or nothing and posts nothing: its caller gets the error.

## How it works

- **`src/notify.rs`**: `action_error` and `background_error` take a summary
  and a body and post through GIO on the session bus without waiting, never
  replacing an earlier one. App name Surfboard, icon `surfboard`, hint
  `desktop-entry=surfboard` (Plasma's per-app notification settings), and
  `transient` for action errors. Bodies are plain text, and Plasma advertises
  `body-markup`, so `&`, `<` and `>` in a body are escaped (added
  2026-10-24 with [slice 6](launch-early-exit.md); before, a body such as
  "D&D" or "a<b>" could show wrong or lose text). Main thread only; the
  restart thread hands its error over through the main context.
- **Pin store** (`pins::load`): a `pins.json` that exists but cannot be read
  or parsed is renamed beside itself to `pins.unreadable-<time>.json`, and
  the notification names that file and says to rename it back once fixed.
  Once moved, later starts find no store and stay quiet. If the rename fails,
  the notification says pinning will replace the file. Before, a file that
  could not be read at all (not UTF-8, no permission) was skipped silently.
- **Dock-tile launches**: `surfboard-klauncher` writes each failed launch to
  stdout as `{"event":"failed","id","name","error"}` (it was `/dev/null`) and
  still logs it. The dock reads those lines on a thread and posts them keyed
  by app. The name comes from KService, because GIO refuses an entry whose
  program is missing, the usual failure. A cancelled or killed job is not a
  failure.
- **Stacks helper**: `ActionLifetime`'s KIO delegate (every job the helper
  starts with the default delegate) overrides `showErrorMessage` and
  `slotWarning`: instead of a message box it emits `failed(summary, message)`,
  skipping `ERR_USER_CANCELED` (the trust prompt's Cancel) and killed jobs.
  Launches name their subject through a job property (the app, or the app and
  its action). `FileActions` re-emits that and its own menu errors; it is
  resident, so errors that land after the stack hid still arrive. `shell.qml`
  sends `{event: "notify", summary, body}` to the host, which bounds the text
  and posts it keyed by summary. The in-stack error pill is gone.
- **Dock frontend**: the notice pill and the `presentationResult` hook are
  gone; `stackState` no longer carries an error.

## Evidence

- Rig (`~/dev/surfboard-grid-rig/stackpin/`: the real debug dock on a
  disposable config and data home, the patched helper, and `notifyd.py`
  standing in for the notification server). Runs `sp-7` (release 54) and
  `sp-9` (release 55):
  - a refused Add to Dock, then a refused drop: two notifications (in `sp-7`
    the second replaced the first; in `sp-9` both pop up);
  - a launcher with a missing program opened from a stack: "Couldn't open
    Ghost Fixture", "Could not find the program '/nonexistent/ghost-app'";
  - the same app's dock tile clicked twice: two notifications in `sp-9` (a
    replacement in `sp-7`; before the name fix, `sp-6`, the summary showed
    the desktop id);
  - every action notification transient, every one from Surfboard with its
    desktop entry.

  Runs `sp-8` and `sp-10` (an unreadable `pins.json`): one notification kept
  in the history, naming the file and the parse error. In `sp-8` the file was
  left in place; in `sp-10` it was moved to
  `pins.unreadable-20261023-044607.json` with its contents intact, and the
  notification named that file.
- `surfboard-klauncher` alone, offscreen, with a disposable data home: a
  missing entry, a missing action and a missing program each came back as one
  JSON line.
- Offscreen probe on the real native module (scratch program, not kept; run
  `ap-2`): opening a launcher whose program is missing, and running its
  action, reported "Couldn't open Ghost" and "Couldn't open Ghost (New
  Window)" with KIO's reason and no dialog; an untrusted launcher still showed
  KIO's Warning, and Cancel reported nothing.
- Tests: `notify.rs` (parameters match `(susssasa{sv}i)`, never a
  replacement, hints by kind, bodies escaped and summaries not), `pins.rs` (an unreadable store is moved aside
  once, and the notice names the backup),
  `launcher.rs` (only failure lines count, bounded, name optional),
  `stacks.rs` (helper notices bounded, a summary required),
  `fileactions-test` `jobErrorsBecomeNotificationsNotDialogs` (errors and
  warnings reported, cancelled and killed jobs not, no message box shown).
  Checks: `cargo test`, frontend tests and build, node tests, CTest 7/7,
  `SourceTest`, rig InteractionTest, GlassBlobTest and the hosted test.

Not exercised by a run: the menu, dialog and launch helpers missing (each a
two-line call at the point the request is dropped), the stacks deadlines and
the restart failure. How Plasma shows them is the user's live check.

## Limits

- Clicking a broken tile many times posts as many notifications.
- A KIO error raised by a dialog inside a stack action (the properties or
  rename dialog's own message boxes) stays a dialog: it belongs to that
  window.
