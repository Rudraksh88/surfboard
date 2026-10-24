# Apps that quit right after they start

Added 2026-10-24 (ROADMAP: desktop apps in stacks, slice 6, a follow-up of
[slice 5](dock-notifications.md)). KIO counts a launch as done once its process
runs, so an app that died at once looked like a click that did nothing.
KeePassXC did this twice on the user's machine, from a Fan: on 2026-10-23
the dynamic loader missed `libbotan-3.so.13` (exit 127), and on 2026-10-24
the package needed `Qt_6.12` while the system holds Qt 6.11.1 (exit 1). Both
times it was gone in under a second, and the user journal had the reason.

Status: package release 59, checked live by the user on 2026-10-24.

## Decisions (user, 2026-10-24)

1. **Scope**: dock tiles (including files dropped on a tile, which
   `surfboard-klauncher` opens) and stack launchers and their Desktop Actions.
   Only the dock's own launches count: Kickoff, KRunner or Albert launching the
   same app say nothing.
2. **Window**: an exit up to 10 seconds after the process started, measured by
   the unit's own start and exit timestamps.
3. **Which exits**: non-zero exit codes only, and not while another instance
   of the same app is running. Exit 0 stays quiet (a single-instance app
   handing off, a quick quit). So does a process killed by a signal (the user,
   the session or the OOM killer stopped it) and a core dump (DrKonqi already
   reports crashes).
4. **Message**: "*App* quit right after it started". The body is the app's own
   last output line from its unit's journal, or "It exited with status N."
   when it printed nothing. Transient, as other failures of something just
   clicked are. No buttons.
5. **Out of scope, noted as limits**: files a stack opens with their default
   app, D-Bus-activated apps and `Terminal=true` apps (see Limits).

The "another instance" rule comes from this machine's failed units: a second
Albert exited 2 within the second with "There is another instance of albert
running." while `app-albert@autostart.service` ran. The window and signal rules
come from the others: qView aborted with a core dump after 7 s, and DrKonqi
was started for it; Brave and Ghostty were OOM-killed after hours.

## How it works

- **The launchers report what started.** `surfboard-klauncher` writes
  `{"event":"launched","id","name","pids"}` on stdout after a job succeeds
  (beside its `failed` lines); the stacks helper's `ActionLifetime::watchLaunch`
  emits `launched(name, pids)` for its launcher and action jobs, which
  `shell.qml` sends to the host as `{event: "launched", name, pids}`. The name
  is the one failures use (the app, or the app and its action). The host reads
  both in `src/launcher.rs` and `src/stacks.rs` and hands them to
  `src/launch_watch.rs`.
- **The unit.** KIO 6.27's systemd runner starts each launch as a transient
  `app-<desktop id>@<uuid>.service` and reports its `ExecMainPID`. The watcher
  asks systemd for the unit of that PID (`GetUnitByPID`). A process that died
  before the report arrived (the usual case here) has no unit to look up, but
  a failed unit stays loaded, so it is found among the failed `app-*.service`
  units by `ExecMainPID`. An exit 0 unit may be collected first, and that exit
  is quiet anyway. A unit not shaped like KIO's (`app-…@….service`) is not
  watched.
- **The watch.** It subscribes to the unit's `PropertiesChanged`, reads its
  `ActiveState` and each change after that, for 11 seconds. When the unit is
  `inactive` or `failed`, it reads `Result`, `ExecMainCode`, `ExecMainStatus`
  and the start and exit timestamps. It notifies only for `Result=exit-code`,
  a normal exit (`CLD_EXITED`) with a non-zero status, at most 10 s after the
  start. Then it lists the running `app-*.service` units: one sharing the name
  up to the `@` (another KIO launch, or the autostarted copy) means another
  instance runs, and it stays quiet.
- **The reason.** `journalctl --user _SYSTEMD_USER_UNIT=<unit> --output=cat
  --lines=5`: the app's own lines only (systemd's lines about the unit are
  logged from the manager's unit). The last line with text is taken, without
  terminal colours or control characters, bounded to 300 characters and
  escaped, since Plasma reads notification bodies as markup. If the journal has
  nothing yet, it reads once more after 300 ms.
- **Posting**: `notify::action_error`, so each quick exit is its own transient
  notification from Surfboard. Every decision on a failed unit is logged
  (`[launch-watch] <unit>: exit 127 after 4 ms`, or why it stayed quiet).

## Evidence

- Unit tests (`launch_watch.rs`): the exit rules (both KeePassXC statuses
  notify; exit 0, a signal, the OOM killer, a core dump and an exit after 10 s
  do not), settled states, which units count as KIO launches, the running
  sibling (Albert's names), the journal line (colours stripped, the last
  non-empty line, markup escaped, bounded), launch reports bounded and needing
  a name and a real PID. `launcher.rs`: a `launched` line is not a failure.
- On the real user manager, `cargo test -- --ignored real_launch_units`: seven
  units shaped as KIO's (transient, `Type=simple`, `ExitType=cgroup`,
  `app.slice`, `app-<id>@<uuid>.service`), started with `systemd-run`.
  - exit 127 with a loader message: notified, the body is that message;
  - exit 1 with no output: notified, "It exited with status 1.";
  - exit 0, and `kill -TERM` of itself: quiet (both collected as inactive);
  - exit 2 while a sibling `@` unit of the same app runs: quiet, logged as
    "another instance runs";
  - exit 1 after 10.5 s: quiet, logged as `exit-code 1 after 10507 ms` (the
    window, by the unit's timestamps; the change signal woke the watch);
  - a process still running at the end: quiet.

  It stops and resets its units; none were left loaded. Run 2026-10-24, 11.1 s.
- `surfboard-klauncher` alone, offscreen, a disposable `XDG_DATA_HOME` with a
  fixture launcher whose script prints a loader-style line and exits 127 (and
  an action running the same), and one exiting 0: three `launched` lines,
  each with one PID; both 127 units failed with `Result=exit-code`, status 127
  and `ExecMainPID` equal to the reported PID; the exit 0 unit was already
  collected.
- Offscreen probe on the real native module (scratch program linking
  `build/stacks-native`, not kept): `FileActions::open` on the same fixture
  copied into a folder (executable bit set) and the exit 0 one: `launched
  "Exit Probe" [pid]` and `launched "Fine Probe" [pid]`, no failure; the unit
  `app-exitprobe@….service` failed with 127 and that `ExecMainPID`.
- Checks: `cargo test` (196, one ignored), node tests 40/40, CTest 7/7,
  `SourceTest`, rig InteractionTest and GlassBlobTest (both configurations)
  and the hosted test (its usual multi-output skip). The package's own check
  step passed.

Not exercised by a run: the whole chain inside the running dock (the rig has
no systemd user manager), a Desktop Action from a stack's menu (the probe
opened launchers; klauncher ran an action), and how Plasma shows the
notification. A broken app
from a tile and from a stack is the user's live check.

## Limits

- Files a stack opens with their default app, and Open With: KIO's
  `OpenUrlJob` and the Open With actions run their own launcher jobs and do
  not expose the processes.
- D-Bus-activated apps (`DBusActivatable=true`): the bus starts them in its own
  unit, not KIO's `app-…@….service`. Systems where KIO falls back to scopes or
  plain processes (systemd before 250, no user manager) are not watched.
- `Terminal=true` apps: the terminal is the unit's process and keeps running
  when the program fails.
- An app already running outside a unit (started from a terminal) is not seen
  as another instance, so a hand-off with a non-zero exit would notify.
- An app that exits non-zero within 10 s because the user quit it that fast
  notifies.
- KIO leaves each failed unit loaded (it does so already for every failed
  launch); the dock does not reset them, so `systemctl --user status` and the
  journal still show them.
