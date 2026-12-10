# surfboard — Roadmap / Backlog

Ordered **cheapest effort → meatiest**. Tackle top-down. Keep this file updated
as items land or shift.

## Backlog — post-packaging wave (2026-08-07)

Improvise beyond the letter of each item where it helps; leave a note in the
commit when you do.

1. **Dock position: Top / Bottom / Left / Right** _(meaty — phase it)_
   (The formerly mislabeled "Position on screen" control is now "Dock style".)
   a. Top: mirror of bottom (anchors, gravity, dodge math, popup/tooltip/menu
      anchoring flip).
   b. Left/Right: real work — magnification axis, plate geometry, row layout,
      envelope sampling, edge strips, every anchored helper surface.
   Bottom-anchored assumptions live in dock-geometry.js, visibility.rs, plate,
   tooltip, menu margins, thumbnail anchoring.

## Backlog

0. **Glass rim colour gain in Better Blur DX** _(meaty, next session; noted 2026-11-09)_
   The Grid's and the popup's bell rim (docs/stacks-grid-revamp.md, "Bell
   rim") adds white light only; Rex's rim is also a ~1.9× gain on the colour
   under it. Plan: the fork multiplies the blurred backdrop inside the rim and
   glow band, from a per-surface spec relative to the surface's own outline,
   published once per style. Handoff:
   `~/dev/surfboard-grid-rig/HANDOFF-glass-color-gain.md`.

1. **[NIT/BUG] Tooltip background visibly updates while scrubbing**
   _(moderate; parked by the user 2026-10-25)_
   Scrubbing icons, the tooltip's background sometimes visibly updates, mostly
   lightening (Spectacle -> Telegram); the user sees it with Better Blur DX
   disabled too, so it is not the blur. Measured so far
   (`~/dev/surfboard-grid-rig/tipstale/`, README): a 120 fps recording (blur
   on) shows the fill ~10% too dark after many label changes, snapping lighter
   1-23 frames (up to ~190 ms) later; the headless rig with the tooltip helper
   alone (the user's settings and wallpaper, lossless captures every 4.4 ms)
   shows no snap with or without blur, and a jump onto lighter wallpaper
   lightens the 32% fill at once, as translucency should. Next: ask whether the
   lightening is instant or a beat late; if late, run the whole dock in the rig
   with that capture path.

2. **Ubuntu 26.04 LTS** _(planned, after the first release; user 2026-12-11)_
   The Distributions workflow builds Arch, Fedora 44, Tumbleweed and Debian
   testing; Ubuntu 26.04 stops on two things of ours
   ([docs/install.md](docs/install.md), "Where it builds"):
   a. libturbojpeg 2.1.5: the stacks adapter's `turbojpeg` crate (1.x) wants
      3.0. Use a crate version on the 2.x API, or make the reduced-size
      JPEG decode optional (the pure-Rust decoder is already the fallback).
   b. plasma-wayland-protocols 1.20 has screencast v5, without the `serial`
      event the thumbnailer takes as authoritative (`thumbnailer/
      screencasting.*`): build without it when the protocol file lacks it,
      on the deprecated `created` event.
   Then: Quickshell comes only from a PPA there (none packaged), and KWin
   6.6 has never run Surfboard, so it needs a real Ubuntu session (VM)
   before the docs call it supported. Debian 13 (Plasma 6.3) stays out.

5. **Window matching editor** _(meaty)_
   Keep match-rule authoring in the full Settings window, not the dock surface.
   Expose live app/window identity samples, rule validation, priority, match
   mode, and launch timeout; retain lightweight name/icon overrides in the dock.

## Active — dock surface port to QML (2026-10-31)

- **Goal.** Replace the WebKit dock surface with QML in the stacks Quickshell
  process; the Rust host and the helpers stay.
- **Why.** Measured: about 1.1 GB PSS plus 670 MiB VRAM for WebKit, against
  about 150 MiB plus 60 MiB for a QML probe.
- **User's bar.** Lowest memory, native refresh (120 Hz), behaviour and visuals
  unchanged. The only perceptible difference should be memory, plus rendering
  at the true output scale.
- **Plan and slices:** [docs/qml-dock-port.md](docs/qml-dock-port.md).
  **Checklist:** [docs/qml-dock-parity.md](docs/qml-dock-parity.md).
- **Status.** Slices 0–5 are user-verified (2026-10-31):
  - slice 0, the parity rig and WebKit reference captures;
  - slice 1, the host seam and static QML dock (releases 69–70);
  - slice 2, magnification at a solid 120 Hz with no late frames and no
    shimmer (release 71).
  - Slice 3, interaction (clicks, wheel, menus, the thumbnail popup, stacks,
    launch bounces, enter/exit, pin flash, press darkening) and the port
    fixes (a launch ends with its process, every end lands, auto-fit eases)
    are user-verified (releases 74–75: release 75 fixed a one-frame
    fallback-letter flash on auto-fit and the missing pin flash from
    Dolphin's Add to Dock).
  - Slice 4, drag (reorder with its springs, drag-out, external drops), is
    user-verified (releases 76–77; 77 fixed icons and a separator
    overlapping while an external drag's slot opened or closed).
  - Slice 5, visibility (the streamed hide/reveal slide and reveal gate,
    the startup reveal springs, cold start hidden, the bounce's hidden
    track), is user-verified at 120 Hz (release 78). In the rig, startup is
    about 95 ms quicker than WebKit to `startuprevealdone` and the dance
    starts about 265 ms sooner. The nit about a bouncing or hovered icon
    during hide/reveal spam is fixed in release 79 (user-verified). Release 81
    reads the bounce's hidden clearance and the window's bounce headroom from
    the launch keyframes, so adding or tuning a launch animation needs no
    other change (user-verified).
  - Slice 6, the cutover (release 82, user-verified). QML is
    the dock; the WebKit dock path is deleted in release 85 (user-verified).
    Settings runs in its
    own process (`surfboard --settings-surface`) that exits on close: the
    in-host Settings left its WebKit web and network processes running after
    every close (about 200 MiB per open, measured), now none remain. The
    asterisk badge draws the page's glyph; the QML dock menu and Settings
    leave out the web-only developer tools; icon shadows stay unimplemented
    in QML (user decision), and the dead setting was removed for the release
    (2026-12-05). Release 84 draws the badge count sharp and
    centred (user-verified).
- **In progress.** Slice 7 moves Settings to Quickshell/QML, in its own
  process, section by section behind `SURFBOARD_SETTINGS_FRONTEND=qml`
  (the parked WebKit Settings-opening work is not resumed). Stage 1
  (release 86 user-verified, "looks exactly the same"; release 87 centres
  the window-light glyphs): the window, its chrome, the sidebar, the scroll
  pane and Appearance; in the rig, Settings open is
  634–666 MiB for the tree against WebKit's 757, and nothing stays after
  close. Release 88 fixes stale slider commits, picker cancellation during
  a drag and colour-well toggling, with QML interaction tests in the native
  checks (user-verified 2026-11-02). Stage 2 (release 89, user-verified
  2026-11-02): Layout, Behavior and Window previews, matched against WebKit
  in the rig, with their messages checked end to end. Release 90 hardens
  group/per-row restores, coupled slider clamps and sparse visibility edits,
  with canonical-echo interaction tests (user-verified 2026-11-02). Stage 3
  (release 91, user-verified 2026-11-02): Files and menus and Stacks; the
  host sends the QML window each app icon rasterised to 64 px, so opening
  Files adds 12 MiB rather than 37 (WebKit: 36). Release 92 cancels discarded
  Grid glass edits, fixes the test locale, and bounds catalogue decoding to
  one cancellable worker with one queued replacement; release 93 keeps that
  worker alive after a decoder panic (user-verified). Stage 4 (release 94,
  user-verified 2026-11-03): Presets, Advanced and Updates. Dates follow
  the user's time format (LC_TIME), the Advanced page shows plain status in
  place of internal shape numbers (Copy Diagnostics keeps them), and the
  About footnote names Qt Quick (user decisions, 2026-11-03). Preset save,
  load, delete, import and export match WebKit end to end through the host
  dialogs. Release 95 (the user's nits, user-verified) centres row text
  optically, one device px lower than the page's line boxes put it, and shows
  changed dots without a fade when a page opens. Release 96 displays preset
  names literally and clears stale Copy Command success feedback after a
  failed retry. Release 97 is the keyboard pass for every section (user
  decisions, 2026-11-03): rings after a key only, and the sidebar as one Tab
  stop with Up/Down. Every control is a Tab stop except the traffic lights.
  Menus, the colour picker, sliders and fields work from the keyboard, the
  column scrolls by keys, and Tab reveals what it focuses. Release 98 makes
  picker preset rings visible in their own colours. Release 99 hardens number
  edits against delayed echoes, restores their opening value on Escape, and
  keeps Tab's select-all across untouched echoes. Keyboard opens finish their
  reveal scroll; pointer opens stop a glide in place. The corrected Wayland
  rig checks the slider and number field separately without a cancellation
  deadline, and supports Icons both matching and differing from baseline.
  Release 100 makes the QML Settings the default (stage 5, step 1).
  Release 101 (stage 5, step 2; user-verified 2026-11-04) deletes the WebKit Settings, the Svelte `frontend/`, bun and
  `webkitgtk-6.0`. Node stays only as a `checkdepends`, and the host
  assets move to `assets/`. The host no longer maps WebKit, JavaScriptCore
  or soup: about 18 MiB less PSS in the rig, and the package shrinks from
  11.5 to 6.9 MB. That ends slice 7. Open: twice after the install, a
  hidden cold start revealed the plate without icons (the startup sequence
  never ran; not reproduced on the rig). Release 102 adds a one-second
  watchdog that runs the startup reveal itself and logs the gate's state
  (user-verified 2026-11-04). Release 103 tracks the actual bounded stacking
  wait, recovers a lost reveal after hidden warm-up, and cancels pending
  attempts on hide so stale callbacks cannot consume the next reveal.
  The stall came back three times after installing release 124 with the
  watchdog never armed; release 125 (2026-11-08) logs every host fallback
  that raises the plate without the dock, rescues the row and icons from
  there and from a stuck gate, and posts one notification per rescue
  ([qml-dock-port.md](docs/qml-dock-port.md), "Startup rescue"; root cause
  still open). Release 136 (2026-11-13, user-verified) brings the icons
  back when an output goes away: a VT switch had destroyed the icon window
  for good, and gtk-layer-shell's re-map put the plate over the icons
  ([qml-dock-port.md](docs/qml-dock-port.md), "Output loss").
  Release 104 (2026-11-04, user-verified pixel for pixel) recovers from
  the GTK 4.24 / KWin 6.8 system upgrade. GTK now owns each surface's
  background-effect object, and a second one is a fatal protocol error, so
  the plate and tooltip blur regions travel as render content instead
  ([gtk-4.24-kwin-6.8-upgrade.md](docs/gtk-4.24-kwin-6.8-upgrade.md)).
  Memory follow-up (release 108, 2026-11-05): the host no longer keeps
  icons as base64 (69 → 39 MiB in the rig), and a stacks helper that has
  shown a stack is replaced 10 s after it closes (232 → 71 MiB; after a
  Grid, about 135 MiB with the replacement warmed so the next Grid opens as
  fast as a warm reopen, release 109). The merge
  into one process was dropped by decision. The Quickshells show as
  `surfboard-dock`, `surfboard-stacks` and `surfboard-settings`, and the
  global menu names Settings. Release 110 tunes Quickshell's jemalloc (2
  arenas, 1 s decay, background purging): dock surface 184 → 90 MiB,
  Settings 200 → 120 MiB, the dock's whole process tree 558 → 289 MiB since
  release 107 ([qml-dock-port.md](docs/qml-dock-port.md), "Memory
  follow-up").
- Icon glass (release 105, 2026-11-05, user-verified): translucent icons
  (Trash, the stack's close arrow) blur what is behind them, shaped by
  their own alpha. The row goes without glass while a drag's lift shadow
  shows. It needs the Better Blur DX fork's `<class>@dock` shape
  key (`surface-key-dock`); without it, no glass
  ([dock-icon-glass.md](docs/dock-icon-glass.md)).
- Adaptive dots (2026-11-07, rig-verified): over light backdrops the
  running dots and the separator turn plus-darker, each at its own x. The
  Better Blur DX fork reads the dock's blurred backdrop along the dot row
  when it re-blurs anyway (`surface-probe`) and signals only on change
  ([adaptive-dots.md](docs/adaptive-dots.md)). The dock icon tooltip's
  text turns dark too, from its own probe (release 121), and so do the
  Fan's filename pills, each from points along its own label (release 123,
  rig-verified; fork capabilities `surface-probe-points`,
  `surface-key-utility`). An empty or unavailable Fan shows its message
  as a dock tooltip over the folder tile.

## Active — bounded folder stacks (2026-09-21)

- Fan and Grid folder pins: bounded recent-file stacks (Grid at most 50, Fan
  default 8) with image/video previews, native file actions and drag-out. Dock
  integration, pre-packaging hardening, packaging on the system Quickshell and
  the [Grid visual revamp](docs/stacks-grid-revamp.md) are done, user-verified
  on one output (master builds package release 34). Multiple outputs and
  hot-unplug pass in the headless rig (2026-09-28). Pending: a real second
  monitor for that; Fan's tilted thin-line beading. The
  [settings stage](docs/stacks-settings.md) is done (2026-09-29): Settings →
  Stacks sets Grid glass and selection colour, thumbnails, video previews, the
  Fan's curve, new-folder defaults and the preview cache size. PDF
  previews are deprioritized (last, or skipped).
  [Current state, scope and chronology](docs/stacks-plan.md); detail in
  [teardown](docs/stacks-blur-teardown.md), [thumbnails](docs/stacks-thumbnail-coverage.md)
  and [video previews](docs/stacks-video-thumbnails.md).
- **Desktop apps in stacks**, next slices ([record](docs/stacks-desktop-apps.md);
  slice 1, the hang fix and the icon cache are done, see below):
  2. **Launcher menu extras** _(package release 52, user-verified live
     2026-10-23, commit 4d21fce; release 53 sends refusals as system
     notifications)_: the entry's Desktop Actions at the top of a launcher's
     right-click menu (replacing KIO's unfiltered copies, which skipped the
     trust prompt), and Add to Dock from that menu (before the first
     separator; it and drops report refusals) and by dragging a launcher out
     of a stack onto the dock.
  3. **Not installed state** _(package release 56, user-verified live
     2026-10-23)_: a launcher whose `TryExec` program is
     missing (Spotify, VLC and Zed Dev on the user's machine) is dimmed,
     labelled "Not installed" in the Grid and sorted under that kind, and a
     click posts a notification explaining it and leaves the stack open;
     pinning one is refused.
  4. **Custom icon and name for folder pins** _(user, 2026-10-23; package
     release 57, user-verified live 2026-10-23;
     [record](docs/folder-pin-presentation.md))_: Rename… and Change Icon… on
     folder pins as on app pins; the default icon is the one Dolphin shows
     (the folder's own, else a special folder's); the Grid's title follows a
     custom name; the Fan's overflow pill names the actual file manager.
  5. **All dock messages as system notifications** _(user, 2026-10-23; taken
     before slices 3 and 4; release 54 checked live, release 55 with the
     user's change; [record](docs/dock-notifications.md))_: the dock's notice
     pill, the stack's error pill, KIO's error boxes in stacks and failures
     that were only logged (a dock-tile launch that failed, a missing menu or
     dialog helper, an unreadable `pins.json`, now moved aside first) all post
     through `src/notify.rs`, each failure its own notification. Settings and
     the edit dialog keep their inline messages.
  6. **Apps that die as they start** _(follow-up to slice 5, user 2026-10-23;
     package release 59, user-verified live 2026-10-24;
     [record](docs/launch-early-exit.md))_: KIO counts a launch whose process
     exits at once (KeePassXC: a missing library, then a missing Qt symbol) as
     started, so the click looked dead. Dock tiles and stack launchers report
     their launch's PIDs; the dock watches its `app-…@….service` unit and a
     non-zero exit within 10 s, with no other instance running, posts "*App*
     quit right after it started" with the app's last journal line.

- **Multi-selection in the Grid** _(done, user-verified 2026-10-26)_: as in
  Dolphin, Ctrl and Shift clicks, keys and a marquee dragged from empty space
  select several items, for opening, the context menu and dragging out
  together. The stacks product contract deferred multi-selection
  ([docs/stacks-plan.md](docs/stacks-plan.md), "Product contract"). Decisions,
  slices and progress: [docs/stacks-grid-multiselect.md](docs/stacks-grid-multiselect.md).
  Slices 1 (selection, marquee, Escape, subtitle), 2 (the menu, opening and
  drag for several items, and drops of several files on the dock) and 3 (a
  mixed drop pins what it can) done.

## Far Future / On Demand

- **Reduce transparency (accessibility)**
  One switch that turns off the decorative blurs and glass, for weak GPUs and
  readability, like macOS's Reduce Transparency: in folder stacks the Grid's
  scroll edges and header pill backdrop, glass pills and plates, and their
  compositor blur regions; possibly the dock's own surfaces too. Individual
  effects stay always on without toggles of their own (decided 2026-09-27
  with the Grid pill's backdrop blur, [docs/stacks-grid-revamp.md](docs/stacks-grid-revamp.md)).

- **Pin model phase 6 — provider seam → plugin framework**
  External providers, live icons and jump lists ([docs/pin-model.md](docs/pin-model.md)).
  Folder stacks now have their own bounded active scope above; existing
  window-count badges remain, unread providers defer.

- **Non-Arch distro packaging (deb/rpm/AUR-publish)**
  Today: pacman package (local-tree PKGBUILD) or run-from-checkout via
  install-desktop.sh — the Updates section detects which and shows the right
  command. Build real packaging only when there's a non-Arch user to ship to;
  the checkout flow deliberately skips the systemd unit, icons, and /usr
  binaries.

- **Automatic presentation-icon reload**
  Name/icon overrides support explicit reload with a resolved-icon cache. Add
  file/theme monitors for `auto` and persisted owned bytes for `never` only when
  those policies have a settings surface and a demonstrated use case.

- **Compositor-side dock surface profiling and startup orchestration**
  Profile the complete KWin stack before attempting another startup timing fix:
  the WebKit icon layer, native GTK plate and tooltip layer-shell surfaces,
  surface commits/damage, frame callbacks, same-layer ordering, and the
  compositor blur effect. A detached icon-only instance reached the full 120 Hz;
  with the plate/tooltips present the dock was observed around 100 Hz, dipping to
  70–90 under load. The icon layer also shows the visible corruption and appears
  to inherit compositor-side stalls/pulls, so do not assume this is solely
  frontend animation cost. A plate-first readiness/remap experiment was discarded
  after introducing stacking regressions. Use the icon-only result as a baseline,
  measure each native/blur surface incrementally, then design any startup
  synchronization from those traces rather than adding another timing handshake.

## Done (recent)

- **Sort direction in folder stacks** (2026-10-23, user-verified live,
  package release 58;
  [record](docs/stacks-sorting.md#direction--2026-10-23)): each folder's menu
  offers its sort's two directions under Sort by ("Newest First" / "Oldest
  First", "A to Z" / "Z to A"); changing the sort starts it over in its
  natural direction, and the adapter selects the first entries of the
  reversed order.
- **Desktop entries in folder stacks launch their apps** (2026-10-21 to
  2026-10-23, user-verified live, package releases 49 to 51; commits
  723b93d, 7cecdc5, 44f0d39; [record](docs/stacks-desktop-apps.md)): a
  `.desktop` file in a Fan or Grid shows its app's name and icon, kind
  Application (or Web link), sorts and filters by that name, and a click
  starts the app through KIO with KDE's trust check, in its own systemd unit.
  The adapter reads entries as KConfig does (0 differences from KService over
  404 launchers in eight locales). The live check found the resident helper
  quitting, then hanging in teardown, when a launch ended after the stack hid
  (Qt's quit lock): fixed. Launcher icons are cached on disk as previews are,
  keyed by the resolved icon file and the color scheme, so they follow
  `.desktop` edits, icon theme switches and upgrades; reopening is instant.
- **Icons always end above the plate at startup** (2026-10-21, user-verified
  live, package releases 47 and 48): the plate announced PLATE_MAPPED from a
  GTK tick, before its first frame was painted, so a slow first paint could
  let the icon window's one-off re-raise (ZPR-25) land under the plate for
  good. It now announces once KWin has stacked it, and the startup icon
  reveal waits for the re-raise, so the re-raise's brief unmap is never
  visible. Reproduced and verified in the headless rig
  (`grid-rig/stack-order.py`).
- **Sort by for folder stacks** (2026-10-21, user-verified live, package
  release 46): a pinned folder's menu offers Name, Date Added, Date Modified,
  Date Created and Kind, per pin, for Fan and Grid; Settings → Stacks → New
  folders gains Sorted by. Date Modified stays the default. Date Added is
  derived from the stat (birth time, or a status change after the last
  write). Kind sorts by the Grid's own label, matching QMimeDatabase on every
  Downloads name. A bounded selection makes every sort faster than before
  (Downloads: 15.1 ms before, 11.9–14.3 ms now).
  [docs/stacks-sorting.md](docs/stacks-sorting.md).
- **Blur no longer peeks past the stacks and the dock plate** (2026-10-21,
  user-verified live, package release 45; Better Blur DX fork 6a59d53,
  1749b08, 4c5fa70 and 9f7501d): what the handoff called beading was the
  compositor blur showing a pixel beyond the Fan labels, the Grid panel and
  the plate. The fork's alpha mask now sits where KWin draws the surface,
  gives antialiased edges their real coverage, and caps straight edges at
  the published paint inset. The plate publishes its own alpha
  (`src/plate_blur.rs`) instead of relying on the superellipse, which only
  approximated its cubic corners. The last faint line on the plate's sides
  was the edge pixel's blur share: geometric coverage over-blurs a
  translucent outline's edge, and the fork now composites it exactly
  ([docs/squircle-surfaces.md](docs/squircle-surfaces.md), "Better Blur DX
  alpha pass"; fork `docs/surfboard-integration.md`).

- **Tooltips beside an open context menu** (2026-09-29, user-verified live,
  package release 36): while an icon or dock menu is open, dock tooltips show only
  where the menu leaves room, as beside an open Fan or Grid. The menu helper
  reports the spans its root and open submenus cover in the tooltip band; the
  dock hides every tooltip from the right-click until that first report.
  Verified against compositor placement in the headless rig
  ([docs/context-menu.md](docs/context-menu.md), "Tooltips beside an open menu").

- **Larger, zooming, configurable counter badges** (2026-09-05): badges now
  default to a 22px pill with 12px type, and their complete presentation and
  corner offset scale with the icon off the existing per-frame magnification
  value and bottom-center origin. The badge rides `.ico`'s raster contract --
  laid out at the max-zoom metrics and GPU-scaled DOWN, resting box unscaled and
  device-grid-snapped (see docs/high-refresh-rendering.md, Fix 2f) -- so it adds
  no second animation clock, no per-frame badge layout, and no upsampled layer.
  Appearance Settings now expose live, persisted badge and text sizes plus fill,
  text, and outline colors; all values are host-normalized, preset-aware, and
  independently restorable.

- **Larger, configurable indicator dots** (2026-09-05): the running indicator
  defaults to 6px instead of 4px and has a live, persisted 2–12px Layout slider
  that participates in preset baselines and group restore. Size and offset are
  normalized together against bottom padding in both host and frontend geometry,
  so every accepted combination stays inside the indicator lane. CSS
  `plus-lighter` was deliberately rejected: the dot is painted into WebKit's
  transparent icon surface while its intended destination—the dock plate—is a
  separate native KWin surface, so CSS blending cannot sample those plate pixels;
  applying it would be a misleading no-op rather than the requested blend.

- **Thumbnail popup and tooltip share one vertical arrow anchor** (2026-09-05):
  both helpers now start from the frontend's same logical arrow-tip position.
  The host converts that once for the thumbnailer's true-screen-edge layer,
  folding in the tooltip's floating-margin compensation, zoom/no-zoom baseline,
  and user vertical offset. The thumbnail keeps its fractional-scale x snap but
  no longer rounds y to a different even pixel, so equivalent arrows land at
  the same screen Y in floating, docked, reserving, and auto-hide modes.

- **Launch bounces stay below the edge while the dock is hidden** (2026-09-05):
  the dock row and native plate retain their exact original rigid slide. A
  separate transform wrapper on actively bouncing icons alone distributes the
  necessary correction over the original full easing curve, using the live zoom
  amount so it travels only as far as the current face and animation peak
  require; once fully hidden it reserves the maximum for config changes. Reveal
  reverses the same continuous correction. This avoids changing the whole dock's
  speed, concentrating extra motion at the endpoint, or introducing the clipped
  hang caused by an endpoint-only bump. The inner bounce remains alive and
  painted throughout—there is no opacity, visibility, animation-state, or other
  paint-suppression toggle at the WebKitGTK/KWin boundary. Geometry regressions
  cover the default, unmagnified, and maximum normalized icon sizes plus the
  correction's endpoints, midpoint, clamping, and monotonicity; the frontend
  suite and production build pass, and the final motion was verified live with
  no remaining nits.

- **Large icons remain painted after magnification ends** (2026-08-30):
  WebKitGTK could discard a canvas backing texture when the post-zoom relayer's
  display toggle crossed its larger-layer path—observed at 65 logical pixels on
  the 2× backing grid—leaving icon art blank until a later raster-ladder update.
  The relayer now explicitly damages every restored canvas by repainting its
  cached resting mip after the batched reflow; this adds no icon decode or mip
  rebuild. A frontend ordering regression covers hide, reflow, restore, and
  repaint. Sizes 64, 65, 77, and 96 were verified live with magnification both
  enabled and disabled.

- **Stationary edge-trigger reveal ownership made deterministic** (2026-08-30):
  the visibility manager now carries pointer ownership explicitly across the
  trigger-strip to committed icon-input-region handoff. If KWin emits the strip
  leave but drops the paired icon enter for an unmoved pointer, expiry and stale
  crossing/watchdog callbacks can no longer retire the reveal; a real icon
  crossing or later motion promotes or releases that provisional ownership.
  Strip and icon motion also repair missing enters, and delayed reveal callbacks
  revalidate their live owner before firing. A state regression covers the exact
  enter-once/no-motion sequence. Zero-delay and delayed configurations were both
  stress-tested live.

- **Switcher-visible Plasma configuration windows surfaced as distinct tasks**
  (2026-08-30): the task filter now admits only titled `plasmashell` windows
  that KWin keeps in Alt+Tab, while the desktop, panels, popups, notifications,
  and every unrelated skip-taskbar window remain excluded. Unmatched wallpaper
  and plasmoid configuration windows receive UUID-keyed tiles named from their
  window titles, activate independently, and intentionally expose window
  controls without launch or pin actions. Ordinary applications and explicitly
  pinned/custom-matched Plasma windows retain normal app grouping. Native and
  frontend regression tests cover the boundary; all behaviors were verified
  live with multiple configuration windows.

- **Browser/PWA matching and redirected launch feedback fixed** (2026-08-30):
  implicit executable fallback now declines shared-host aliases when a desktop
  entry has a more specific WM class, preventing generic Brave windows from
  claiming pinned Brave PWAs while preserving exact app-id, explicit-rule, and
  safe launcher matching. Optimistic launch feedback also settles when the new
  window is legitimately owned by a sibling custom-match pin (Dolphin/Trash)
  or by a safe host alias (`kcm_bluetooth`/System Settings), without transferring
  active-window ownership to the launcher. Regression fixtures cover generic
  Brave, Brave Origin, Linear, Spotify, Dolphin/Trash, and KCM redirects; all
  three behaviors were verified live.

- **Meaningful Reload Dock UI and full Restart Surfboard actions** (2026-08-30):
  both the dock menu and Advanced Settings now use typed host commands with
  consistent labels. Reload Dock UI re-reads `pins.json`, refreshes matcher and
  presentation metadata/icon caches, hides any stale tooltip, and reloads only
  the WebView while native helpers remain resident. A malformed pin file keeps
  the valid in-memory layout. Restart queues a non-blocking restart of the
  complete systemd user service, replacing the host and every helper in its
  control group. Parser, pin-store, service-target, and menu-order regression
  tests cover the paths; both actions were verified live.

- **Dock context menu organized into deliberate groups** (2026-08-30): the
  global menu now keeps separator and content controls together, uses native
  section headings for **Dock Style**, **Launch Animation**, and **Dev Tools**,
  and leaves **Settings…** isolated at the end. Labels use consistent title
  capitalization, including **Open Web Inspector**, **Show Layout Bounds
  Overlay**, and **Show Previews for Single Windows**. Existing action ids,
  check/radio state, separator-context enablement, and native keyboard behavior
  remain unchanged; an exact-order menu-spec test locks the hierarchy.

- **Non-launching desktop actions no longer start launch feedback**
  (2026-08-30): desktop actions whose stable id or label identifies Quit,
  Exit, Stop, Terminate, or Kill still dispatch normally, but a stopped tile no
  longer enters the optimistic launch-bounce state. Genuine Open/New Window and
  other launch-capable actions retain their feedback. Covered by menu intent
  regression tests and verified live with a non-running pinned app.

- **Optional portable pins in preset exports** (2026-08-30): Preset exports
  keep pins off by default and embed them only through the transient Include
  pins toggle. The portable payload preserves app order, separators, match
  specs, names, theme icons and bounded inline icons while omitting runtime ids
  and machine-local paths. Pin-bearing imports validate installed desktop
  entries and matcher rules per pin, then offer Merge and Replace in the shared
  dialog with Merge selected as the safe default; a non-empty payload with no
  usable pins cannot replace the dock. Stored presets remain settings-only,
  and pin writes are atomic before the live layout changes. Verified live by
  exporting 22 pins and merging the same file back without changing pins.json.

- **Independent squircle-glass tooltip** (2026-08-29): tooltips now own their
  Dual / Glass choice, tint, opacity, outline colors, glass light bands, edge
  controls, radii and cubic character independently from the dock plate. Dual
  preserves its established rounded body; Glass defaults to a compact 12px
  squircle body inspired by the macOS 27 reference, with a quieter
  tooltip-specific painter. Better Blur DX receives the tooltip exponent and
  applies it only to `surfboard-tooltip`, so its frost matches the native
  corners while pointed thumbnail popups stay rounded. Fade was deliberately
  omitted after confirming the available Wayland effect protocols expose no
  blur-opacity channel—fading only GTK content recreates the old full-strength
  frost flicker. Verified live across mixed dock/tooltip styles and zoom states.

- **Thumbnail arrow tracks the magnified icon centre** (2026-08-29): the
  popup body retains its stable resting-icon anchor while a lightweight
  `thumbanchor` update follows the icon's live visual centre through zoom,
  including the displaced edge icons. The QML point and Better Blur DX mask
  consume the same clamped surface-local centre, keeping the drawn and blurred
  arrows synchronized without replacing window specs or restarting streams.
  Verified live with zoomed edge icons.

- **Long context menus paginate instead of clipping** (2026-08-28): groups
  with up to 12 windows keep their direct native activation rows; larger
  groups replace that run with bounded `Windows 1–12`, `Windows 13–24`, …
  submenus. Page lists recursively group at the same limit, so neither a page
  nor an extreme page index can grow without bound. The existing QMenu
  submenu path preserves Kvantum styling, hover, keyboard navigation, active
  dots and activation ids; `Minimize All` and `Close All` remain directly
  reachable on the root. The native bottom-margin clamp is also valid when a
  future non-window contributor makes the root taller than the screen.
  Verified live with the formerly clipping long list; regression coverage
  exercises the 12/13 boundary and 25, 48 and 145 windows.

- **Auto-fit icon size** (2026-08-28): a crowded dock now shrinks its icons so
  the whole row — *including the magnified envelope, at any cursor position* —
  stays on-screen. `fitIconSize` (dock-geometry.js) scans candidate sizes down
  from the configured one, each evaluated through `dockGeometry()` itself so
  clamping stays in step, against `rest + base·bump·maxZoomMass + 2·padX ≤
  screen − 2·margin`; `maxZoomMass` (zoom-envelope.js) is the closed-form
  cursor-independent bound on the zoom mass — full-kernel integral over the
  cell norm, capped at the icon count. The magnified row is centre-anchored,
  so bounding its total width bounds every edge excursion. Counts come from
  `displayTiles`, which never carries the transient external-drop placeholder
  — a drag-over cannot oscillate the size; pins/windows coming and going are
  the only inputs, and size changes ride the exact reactive paths the
  settings slider already exercises (rasters re-rung included). Setting:
  `layout.auto_fit_icons`, default ON, Settings → Layout → "Automatically
  resize to fit"; off = today's behaviour (row may run offscreen). Verified
  headless (puppeteer + dist + `__dock` emulation): 32 pins at 1920px → 36px
  icons, row 1804px; toggle off → 58px, row 2508px (overflow); toggle back →
  re-fits live. 116 frontend tests + config tests pass.

- **Survive the KWin effects** (2026-08-21): Overview, Grid, Present Windows and
  Show Desktop no longer fling the dock across the screen — every surfboard
  surface is now a dock-type window, so the effects treat it exactly as they
  treat the Plasma panel. KWin derives a layer surface's type from its
  **namespace**: `LayerShellV1Window` runs the layer-shell scope string through a
  fixed table (`dock`, `desktop`, `notification`, `tooltip`, …) and anything
  unrecognised becomes `WindowType::Normal`. `surfboard-icons`, `surfboard-plate`,
  `surfboard-tooltip`, `surfboard-edge-trigger`, `surfboard-anchor` and the Qt
  helpers' scopes all fell through, so Overview/Present Windows put us in their
  window heap (`windowType: ~Dock & ~Desktop & ~Notification &
  ~CriticalNotification`) — we animated into a tile and vanished — and Show
  Desktop's windowaperture flung us to the nearest screen corner. The fix is the
  scope string, `"dock"`, at nine call sites; no KWin rules, no scripts, nothing
  per-machine. Stacking is untouched (`belongsToLayer()` switches on the
  layer-shell layer, not the type — Overlay surfaces stay on the overlay layer),
  and so is every class-keyed effect rule, because KWin takes the window class
  from the executable name, never the scope. What "survive" means per effect:
  Overview/Grid/Present Windows draw dock windows at their real position and fade
  them with the animation, panel-style; Show Desktop skips them entirely, so the
  dock stays fully visible, which is the macOS behaviour. Full parity through
  Overview would need patched effect QML, and that QML is compiled into kwin's
  qrc.

  Two follow-ons the surfaces alone didn't cover. **Dodge vs Show Desktop**: the
  mode clears the screen without touching window geometry — KWin only marks the
  windows hidden — so an obstructed dodging dock stayed hidden under windows that
  were no longer there. The task list cannot show this, so the dock now reads
  `org_kde_plasma_window_management.show_desktop_changed` (sent on bind too, so a
  cold start inside the mode is right) and `is_obstructed` returns false while it
  is on, matching the panel sliding back in. **Helper surfaces**: menu,
  thumbnail popup, dialog card and its dim were flying for the same reason, and a
  dismissed menu still flashed one restored frame as windowaperture animated it
  back. Dock scope costs `kinetic_scale`'s scale-in (it skips dock-type windows),
  which the popup and card don't need — they animate themselves — and which the
  menu doesn't miss, since it lands on the same fade as every other menu on the
  system.

- **Presets are files** (2026-08-21, [docs/preset-files.md](docs/preset-files.md)):
  each preset is its own `~/.config/surfboard/presets/*.surfboard.json` — the
  export format — instead of an entry inline in `config.json`. The directory is
  the list; there is no index, because one would be a second source of truth
  (two writes per save, with a crash window that leaves a dangling reference)
  and would need reconciling against every file added or removed behind our
  back. `config::load` migrates any inline presets out once, idempotently, and
  only clears the ones that reached disk. The store scans lazily and only the
  Settings window ever asks it anything, so the dock does no preset I/O at all;
  the window re-scans on open, with a refresh button beside Import for a folder
  that changed while it was up. Measured on a real config: 21.3 KB → 2.2 KB of
  config, and the settings snapshot — pushed on every preview tick, i.e. per
  frame of a slider drag — 15.2 KB → 4.7 KB, since the page needs preset names
  and never their settings. Names are not file names (a slug plus a `-2` on
  collision; the real name lives inside the file), writes are temp+rename, and
  foreign JSON in the folder is skipped rather than adopted.

- **Preset import/export** (2026-08-20, [docs/preset-files.md](docs/preset-files.md)):
  a preset (or the live settings) exports to
  `<Name>.surfboard.json` — the envelope plus exactly what `SettingsPreset`
  already serializes, so there is no second schema to keep in step. Import
  validates the *envelope* only: `DockSettings` is `#[serde(default)]`
  throughout with enum keys that degrade to defaults, and `normalize()` clamps
  the rest, so hand-edited and older files load rather than being rejected by a
  schema walk the dock itself doesn't apply. Naming reuses `surfboard-dialog`
  as planned — one text field, `okLabel: "Import"`, helper untouched — and the
  prompt is shown on *every* import, not just collisions, so the user always
  sees what is arriving. `Config::add_preset` only appends: `active_preset` and
  the live settings are left alone (settings-baseline semantics), and a taken
  name is a dialog `reject`, never a silent overwrite. Improvised beyond the
  item: the Current baseline row exports the live settings too, labelled
  `Current settings` once they differ from the active preset, so an exported
  file is never a different dock than the preset it is named after. Two pieces
  of new plumbing: `src/portal.rs` (the desktop's own file chooser over
  `org.freedesktop.portal.FileChooser`, the same one the edit card's "Choose
  File…" opens — probe it with `--check-portal`), and `DialogHost`, which
  replaces the free-function dialog helpers so the dock page and the Settings
  page can both open flows through one resident child and one reader.

- **Unified rename/change-icon dialog** (2026-08-20, contract in
  [docs/unified-dialog.md](docs/unified-dialog.md)): `surfboard-dialog` — a
  lazy-resident QtQuick card on its own keyboard-exclusive layer surface, with
  a sibling `surfboard-dialog-dim` backdrop — replaces the inline in-dock
  editors, so the whole `EditFocus`/`EditFocusSettled` handshake and the
  "input randomly dies" bug family are deleted rather than fixed. The host
  composes the spec from authoritative pin state and owns validate→persist:
  the card submits, disables itself, and waits for `accept`/`reject`. The
  2026-08-15 WIP was parked for a review round; unparked and revised
  2026-08-20. The card leads with the subject's 64px icon (one live preview,
  and the click target for the picker), borderless secondary actions, an "i"
  disclosure that states what the icon field accepts, one text column, and a
  single reserved error line. It is draggable — the surface covers the output
  and stays put while the card moves inside it, input confined by the same
  QRegion that drives the blur; moving the surface by layer-shell margins
  jumped erratically because pointer positions are surface-local and lag the
  commit. Only Save/Cancel/Esc/host-dismiss close it. "Choose File…" is the
  desktop's own portal chooser (`QT_QPA_PLATFORMTHEME=xdgdesktopportal`), with
  the card AND the dim taken down for its duration — the chooser is an
  ordinary window and was opening underneath both. Iterate without building
  the dock: `scripts/dialog-preview.sh` builds `dialog/` alone and plays host,
  and `SURFBOARD_DIALOG_QML_DIR` loads QML from the source tree so cosmetic
  edits need no compile. Trap worth remembering: a bare `/path` in
  `Image.source` resolves against the component's base URL, so it works from a
  directory and silently blanks from `qrc:` — packaged builds only.
  `scripts/install-dialog-kwin-rules.sh` is required per machine, not
  optional: without it better-blur-dx force-blurs the whole rectangular
  surface (shadow margin included) and kinetic_scale animates it.

- **Typed dock/visibility modes** (2026-08-20): `dock_mode` and
  `behavior.visibility.mode` are now `DockMode` / `VisibilityMode` enums
  (config.rs) instead of strings passed around the host, so dock position can
  add branches against exhaustive matches. Improvised beyond the item:
  `behavior.launch_animation` had the same shape (`"a"`/`"c"` plus a hand-rolled
  validity check) and became `LaunchAnimation`. Leniency moved from load-time
  normalization into a shared `key_string_enum_serde!` macro — Serialize writes
  the same stable key, Deserialize maps an unknown key to the default rather
  than failing the load, so hand-edited configs behave exactly as before while
  no caller can hold an invalid mode. `normalized_dock_mode` /
  `normalized_visibility_mode` and the string compares they guarded are gone;
  the bridge's two `DockMode` commands carry the enum, `reserves_space()` /
  `can_hide()` moved onto `VisibilityMode`, and `wants_hidden` matches
  exhaustively. Wire and on-disk formats are byte-identical (verified against
  the live config and `--dump-settings-snapshot`), so the frontend is
  untouched.

- **Docked style: offscreen blur extension removed** (2026-08-19): docked mode
  now presents the plate at its exact logical height and margin zero; its
  canonical path has rounded top corners and square lower corners, shared by
  Cairo paint, input, protocol blur, and hit regions. The old +radius height /
  -radius margin and radius-based exclusive-zone compensation are gone while
  the effective work-area boundary remains unchanged. Better Blur DX recognizes
  a `squircle-flat` override, applies KWin's TL/TR/BR/BL radius order correctly,
  and keeps the bottom edge uninset even for Glass. Mode-aware durable-sync
  messages rewrite the plate override and reconfigure the effect on every style
  change. The plate helper explicitly clears GTK's theme-owned toplevel radius
  so Breeze's `window.csd` clip cannot round the client color and outlines a
  second time while leaving the compositor blur square. Unit/build verification
  is complete and the result is live-verified in both outline styles.
- **Dock behaviour modes** (2026-07-18): Always visible, Windows go below,
  Dodge windows, and Auto hide are implemented with a thin edge-trigger surface,
  configurable reveal/hide timing and span, obstruction tracking, synchronized
  plate/icon slides, and Settings controls. Later drag-to-pin and crossing fixes
  completed the hidden-dock interaction paths.
- **Settings UI** (2026-07-14–19; architecture in
  [docs/settings-ui.md](docs/settings-ui.md)): the lazy related WebView, normal
  frameless blurred window, live typed preview/commit pipeline, persistence,
  responsive shell, and Appearance, Layout, Behavior, Window Previews, Files
  and Menus, Presets, Updates, and Advanced sections are implemented. Semantic
  geometry, top clearance, launch animation, recent-file overrides, and all
  current visibility controls are exposed. Match-rule authoring remains its own
  backlog item rather than keeping this completed UI epic open.
- **Per-desktop app/window management** (2026-08-19): new
  `behavior.current_desktop_only` toggle (Settings → Behavior → Windows;
  default off = all desktops, today's behavior). The filter is one pure
  frontend step: `tasksOnCurrentDesktop` (lib/task-groups.js) applied to
  `tasks` before `buildTaskGroups`, mirroring visibility.rs semantics — empty
  membership / on_all_desktops = everywhere, unknown current desktop fails
  open. Because every consumer reads the already-filtered group, indicator,
  count badge, scroll-cycling, thumbnail popup, and context menus honor the
  filter with zero per-consumer changes; `sendMinGeom` and `refreshThumbSpec`
  re-fire off `displayTiles` reactivity on a desktop switch. Pinned tiles keep
  their slot (groups come from pins — an all-elsewhere pinned app shows idle;
  click launches, which for single-instance apps focuses the existing window),
  unpinned groups leave with their windows; the one-group-per-app_id invariant
  is untouched since tasks are filtered, not groups. No new host traffic: per-
  task `desktops[]` + `on_all_desktops` and the `setDesktops` push (whose
  `current` flag flips on every switch) already carried everything. Setting
  rides the existing behavior patch channel, preset/baseline carry, and
  changed-dot. Accepted quirks: minimize-geometry targets only cover visible
  windows, and a launch that opens on another desktop keeps its bounce until
  the pin's launch timeout.
- **Updates section: real data** (2026-08-14, e52250f): host probes the running
  build vs the source tree it was compiled from (CARGO_PKG_VERSION, binary
  mtime, git HEAD/dirty via CARGO_MANIFEST_DIR) on a worker thread, pushed over
  a new `applyUpdatesStatus` channel; Check for Updates re-probes on demand.
  Local-only — no network, privileged steps stay manual. Placeholder
  automatic-updates toggle dropped. Field test pending the next packaged
  release.
- **Drag-to-pin reveals the dock in Dodge/Auto-hide** (2026-08-08): the
  roadmap hunch held — not a platform limit. A DnD session routes through
  wl_data_device, so the visibility manager's pointer crossings/motion never
  fire during a drag; two `DropControllerMotion` observers fill the gap. The
  strip's arms the same dwell→reveal timer as pointer edge-dwell (no
  replay-swallow — drag enters are deliberate); the webview's holds the
  reveal while the drag is over the dock, then WebKit's existing HTML5 drop
  path pins. Two separate drag flags (strip/dock are separate surfaces; GTK
  doesn't order one's drag-leave against the other's drag-enter), treated
  like edge-linger in `wants_hidden`; `pointer_enter` clears them as
  stranded-flag hygiene.
- **Icon press feedback** (2026-08-08): macOS-style dim — primary pointer-down
  darkens the icon art (`brightness(.72)` on `.icon-bounce`, its own wrapper:
  chaining onto the shadow var dies when shadows are off because
  `none brightness()` is an invalid filter list), cleared on
  pointer-up/cancel/drag-start. Running apps only (launch presses get the
  bounce); ZPR-10 bottom-strip presses dim their routed column via
  `edgeStripTarget`. JS-driven `pressedKey` state, not `:active` (WebKit
  sticky-hover family); separators and the drag follower excluded;
  deliberately no filter transition (would re-blur the drop-shadow per
  frame — press re-rasters once instead).
- **App identity bridging — drag-pin + grouping fixes** (2026-08-08): two bugs,
  one family. (a) Telegram's `.desktop` refused drop-to-pin: KDE's KConfig
  writeback sorts groups alphabetically, so `[Desktop Action …]` precedes
  `[Desktop Entry]` and GLib rejects the whole file (KService tolerates it —
  ctx-menu pin/launches always worked). Drop validation now falls back to a
  relaxed KeyFile parse, gated on the file living in an XDG applications dir.
  (b) Pinned apps opened a second active tile: pins store desktop-file ids,
  windows report Wayland app_ids (`youtube-music` vs
  `com.github.th_ch.youtube_music`, `org.upscayl.Upscayl` vs `Upscayl`).
  PinMatcher gained a tiered fallback bridge for spec-less pins — normalized
  equality (case, `-`/`_`/space, `.desktop` suffix) → the entry's declared
  StartupWMClass → resource_name → reverse-DNS last segment → the entry's Exec
  argv0 vs window process (generic runtimes deny-listed) — tier-major so weak
  bridges never steal from exact matches; custom match specs are untouched.
  Pin dedupe uses the same normalization. Benchmarked against Plasma 6
  libtaskmanager source: it dropped the taskmanagerrulesrc rewrite DB and runs
  6 hardcoded strategies; the bridge now covers every Wayland-relevant one
  except localized-Name matching (skipped: fragile) and snap/AppImage env
  hints (rare here) — regex match rules are the manual escape hatch beyond
  that. StartupWMClass stays a weak tier only: declared values lie (YT Music).
  Note: GIO-unparseable entries skip xdg-activation token minting (launch
  works; window may not take focus).
- **Thumbnail popup tooltip-style arrow** (2026-08-08, 69db014 + d2d01dc):
  the popup now draws the tooltip helper's pointed arrow under itself —
  surface grown by arrow height, width held per the dismiss-ghost rule — with
  a synced pointed blur-region override so the frost follows the point.
- **Squircle dock surface** (2026-07-12, architecture and extension guide in
  [docs/squircle-surfaces.md](docs/squircle-surfaces.md)): the native GTK plate
  now renders a cubic-Bezier squircle with matching dual outlines, GDK input
  mask, and compositor blur region. One scan-converted geometry drives every
  representation and follows animated width/docked-mode changes. Blur negotiates
  KWin 6.7's `ext_background_effect_v1` with legacy KDE blur/contrast fallback;
  wayland-client wraps GTK's connection in guest mode. The build explicitly
  preserves gtk4-layer-shell-before-libwayland linker order so both the plate
  and tooltip retain their layer-surface roles. Adaptive frontend geometry now
  derives plate height, padding, indicator placement, spacing, and related
  regions from semantic icon-size/gap inputs, establishing the base that the
  future Settings UI will make reactive and persistent. The tooltip is now a
  separate `surfboard-tooltip` helper/class, so Better Blur DX policy and
  radius/color overrides no longer have to match the plate.
- **Task thumbnail hover popup** (2026-07-11, design + field notes in
  [docs/thumbnail-popup.md](docs/thumbnail-popup.md)): hovering (350ms dwell)
  or clicking a multi-window dock icon shows live per-window thumbnails —
  KWin direct screencast (`zkde_screencast_unstable_v1` v6, unlocked by an
  `X-KDE-Wayland-Interfaces` desktop-file grant installed by
  `install-desktop.sh`; no portal dialog) rendered by a new QML helper
  (`thumbnailer/`, `surfboard-thumbnailer`) via KPipeWire's
  PipeWireSourceItem on a non-focusable Overlay layer surface. Click a tile
  (or its title) to activate; ✕ / middle-click closes just that window
  (popup stays, streams survive spec updates); minimized windows stream
  current frames and render dimmed; scroll-cycling keeps the popup up with
  a live active-window outline. Dismissal is frontend-owned (250ms corridor
  grace + helper hover events; hard dismissals on click/scroll/menu/drag/
  drop/edit/reload). Click contract redesigned along the way: bulk
  restore-all/minimize-cascade retired for groups (click = popup toggle),
  single windows keep click = minimize/restore, icon middle-click = new
  window. Opt-in "Window previews for single windows" quick toggle persists
  as `thumb_single_window`. Absent grant / non-KWin → helper reports
  `unavailable`, feature silently disables. Probed dead ends recorded:
  GStreamer consumption (unregistered PipeWire nodes), transparent-envelope
  resize animation (blur region lags), stacked-TapHandler double-fire.
- Context-menu slice 5 — toggleable KActivities Recents (ZPR-14): lazy,
  privacy-guarded per-app queries with exact-agent/alias matching, bounded LRU
  cache, stale-request protection, MIME-specific icons, duplicate-label path
  details, and native vibrancy-painted secondary text. The dock menu exposes a
  global toggle; config supports a 1–10 cap and sparse per-app overrides for the
  future settings UI. Menu composition refreshes tile/window/MPRIS state after
  provider waits so the immutable native snapshot is current. Session-scoped
  menu tokens reject cross-helper results for app/dock/separator menus, and
  picks re-resolve current groups while retaining original window/pin identity.
  All five context menu slices are now complete; see
  [docs/context-menu.md](docs/context-menu.md).
- Context-menu slice 4 — Places/Devices for file managers (ZPR-14): tiles
  whose desktop entry declares FileManager get a "Places" submenu (group
  headers Places / Remote / Devices) built from KDE's user-places.xbel
  (quick-xml parse: isHidden/device-placeholder entries filtered; OnlyInApp
  entries deliberately omitted until places are evaluated per file manager,
  file order kept) plus non-shadowed GIO mounts. The list is global,
  change-driven (WATCH_MOVES file monitor — KDE rewrites the store via atomic
  rename — + VolumeMonitor signals) and resent on Ready; only the
  is_file_manager gate travels with app meta. Picks open the location through
  the file manager's own desktop entry (OpenPlace → launch_uris). The Qt menu
  helper now renders per-item icons (theme name, absolute path, or data URI).
  Debug: --check-places / --watch-places.
- Context-menu slice 3 — MPRIS media controls (ZPR-14): a zbus session-bus
  watcher (first Rust D-Bus dep) tracks org.mpris.MediaPlayer2.* players
  (identity, DesktopEntry, PID, PlaybackStatus, Can* caps) and streams the
  list to the frontend (setPlayers; change-only, resent on Ready). Tiles match
  a player by DesktopEntry↔app_id stem, else player PID vs window PIDs (the
  live path for Chromium-family players, which ship no DesktopEntry). Matched
  tiles get Previous / Play-Pause (status-labelled) / Next (+ Stop if CanStop)
  before New Window, each capability-gated; picks dispatch over a new Mpris
  bridge command on a per-pick thread. Debug: --check-mpris / --watch-mpris.
- Context-menu slice 2 — window controls + move-to-desktop (ZPR-14):
  single-window tiles get "Move to Desktop" (All Desktops / per-desktop radios /
  New Desktop, from a newly-bound org_kde_plasma_virtual_desktop_management
  list resent on frontend Ready) and "More" (interactive Move/Resize +
  Maximize/Minimize/Fullscreen/Keep Above/Below toggles), state-checked and
  capability-gated from the full plasma-window state bitfield now carried per
  task. All Desktops uses the leave-every-desktop request path (KWin ignores a
  client-set on_all_desktops bit). Multi-window groups keep bulk actions until
  the thumbnail popup.
- Context-menu slice 1 — nested submenus in the native Qt menu helper: spec
  items may carry nested `items`, built as real QMenus (xdg_popups on the layer
  surface) with the root's focus-out dismiss suppressed while a child popup
  holds the grab. Menu composition extracted to frontend lib/menu-spec.js
  (pure section functions + tests). Danger styling ruled out; submenu
  shadow-gap offset recorded as a Wayland dead end (Kvantum shadow padding).
- Pin model redesign — launch actions / menu contributor slice (ZPR-14):
  `.desktop` Actions are discovered from app desktop entries and shown in the
  app context menu for pinned and unpinned groups, then launched through
  `GDesktopAppInfo::launch_action`. The menu separates app launch actions from
  dock-specific pin controls, suppresses the built-in "New Window" when a desktop
  action already contributes that exact item, and removes pinned tiles by stable
  pin id rather than app id. Pin/drop dedupe now only treats spec-less default
  app pins as duplicates, so explicit-match pins no longer block plain same-app
  pins.
- Window match rule authoring backend: bridge path to replace or clear a pin's
  typed match spec with normalization, bounds checks, regex validation,
  default-rule elision, and immediate task regrouping on success. Enriched task
  identity fields flow to the frontend; `--check-wm` reports the same live
  values the runtime matcher sees, for config-file rule authoring. The editor
  UI itself stays a Settings-UI task; direct `pins.json` edits remain the test
  path.
- Window identity enrichment for matching: Plasma PID and resource-name events
  now feed each task; a bounded `/proc` snapshot adds process name, executable,
  command line, and cgroup without polling the task stream. All fields are
  available to typed match rules and degrade to empty values on process races or
  permission failures. `--check-wm` reports the live identity values for rule
  authoring.
- Pin model redesign — match runtime foundation (ZPR-12): window ownership is
  assigned in Rust through typed match rules (`app_id`/`title`/`pid`/
  `resource_name`/`process_name`/`executable`/`command`/`cgroup`,
  `eq`/`contains`/`regex`, `any`/`all`) with explicit priority and stable pin
  identity resolving overlaps independently of visual reorder. Pins without
  explicit rules retain exact app-ID behavior. Matched pin IDs travel with the
  task stream, per-pin launch timeout replaces the global assumption, and
  minimize geometry now keys by window UUID so host-app windows still animate to
  their owning pin. Rule authoring remains a full-settings-UI task; direct
  `pins.json` edits are the current test path.
- Pin model redesign — presentation overrides (ZPR-16): pinned apps can override
  their display name and icon without changing identity, launch, matching, or
  running-window grouping. One atomic update persists both fields; path, theme,
  and image data-URL icons are validated before saving and cached until explicit
  reload. Context-menu actions edit, reload, and reset each field independently;
  the in-dock editor uses acknowledged on-demand keyboard focus and temporarily
  expands the native input region.
- Pin model redesign — separators (ZPR-26): stable separator pin entries that
  add, remove, and rearrange alongside app pins. Plate sizing, magnification,
  hit testing, menus, minimize geometry, and drag/drop placement all route
  through variable-width row geometry, so separators are true narrow
  non-interactive slots. Hover state freezes while an external pin drop
  settles, and drop completion matches by exact backend pin IDs (no stale
  positional scales or count-based settlement races). Custom separator styling
  stays with the later style work.
- Pin model redesign — phase 1 (schema + migration + identity). Typed, versioned
  `pins.json` (`{version, pins}`) replacing the `Vec<String>` of app_ids; pins are
  now `{id, kind, source}` with a stable generated `id` decoupled from the app_id
  (the foundation for non-app / duplicate / overridable pins). Legacy files
  auto-migrate on load (order preserved, rewritten once). Reorder + storage key by
  `id`; `keyOf` keeps `app_id` for app tiles so pin/unpin stays continuous.
  Behaviour-preserving. Design + remaining phases in [docs/pin-model.md](docs/pin-model.md).
- Dock float modes — Floating / Docked (ZPR-9): a stylistic toggle in both the
  dock menu and Settings. Floating keeps the 8px gap above the screen edge.
  Docked is Catalina/flush: the whole dock drops to the edge (`bottomFill` 0),
  with an exact-size plate whose lower corners are square and top corners retain
  the configured squircle. One reactive `bottomFill` drives all gap-keyed
  frontend geometry (icon
  float, input region, exclusive zone, tooltip/menu bottom, drag rest-Y, edge
  strip). The plate takes a `mode` command; the mode persists to
  `~/.config/surfboard/config.json` and is restored before the plate's first
  frame (no floating flash). Mode switch snaps (plate + icons move together;
  animating across the two-process split isn't worth it for a rare toggle). KWin's
  reserved strut / tooltip push is `exclusive_zone + margin`, so docked's zero
  margin is folded into the exclusive zone (floating unchanged) to keep windows
  off the plate and the tooltip tracking the icon.
  - _Deferred polish:_ the Floating↔Docked switch is an instant snap. A synced
    cross-process transition (ease the icon-row float + the plate margin +
    the exclusive zone in lockstep off one clock, icon window pinned at max height
    so only the input region + plate move) would make it glide, but the two-surface
    / two-process split makes lockstep fiddly — do it only if the polish is wanted.
- Dock menu on empty-area right-click (ZPR-11): right-clicking empty dock space
  (or between icons) opens a native Qt/Kvantum dock menu instead of WebKit's
  clipped GTK one (now suppressed via `connect_context_menu`). Holds an app-name
  header, a disabled `Settings…` entry (placeholder for ZPR-8), and a Dev section:
  Web Inspector (`webview.inspector().show()`), Reload, a Hit-bounds overlay
  checkbox (toggles `__dockDebug`), and an exclusive Launch-bounce radio (double-hop
  / squash & stretch). The Qt helper gained `disabled`, `checkable`/`checked`, and
  named exclusive `radio` groups; the flat layout keeps the hand-tuned layer-shell
  dismiss behaviour (a real nested submenu risks the parent's deactivate-dismiss).
- Bottom hit edge for the floating dock (ZPR-10): the floating gap below the dock
  is now a live hover/click/scroll/right-click target, so slamming the cursor to
  the screen edge still drives the dock (Fitts's law). The icon window drops to the
  screen edge (Rust bottom margin 0) and grows by the gap while its top stays fixed;
  the row re-floats via bottom padding, which also extends its centred hit box
  through the gap as one solid strip (no gaps → no hover jitter). Pointer events in
  the strip below an icon route to that icon column (between-icon gaps stay no-op);
  a `window.__dockDebug()` overlay draws the hit bounds.
- Dock plate no longer floats over fullscreen windows (ZPR-25): the whole dock sits
  on the Top layer (was: icons on Overlay, plate on Top → plate sank under
  fullscreen while icons stayed). Both share Top and hide under fullscreen like a
  Plasma panel; a `PLATE_MAPPED` readiness handshake re-maps the icon window once so
  it stays stacked above the plate within the shared layer.
- Dock startup animation: startup now holds invisible sizing slots until the
  first tile reconcile and row-centering settle, preloads icon images offscreen,
  then reveals the real icons with a per-icon opacity/lift/scale stagger sampled
  from the same damped-spring helper used by drag settle/reorder release. The
  native plate is not mapped until the first real size arrives, so its first
  visible frame already has the correct width and height; startup then only
  slides it up from a small bottom offset. The reveal is scoped to startup and
  leaves hover, reorder, launch, drop, and normal enter/exit animation paths
  unchanged.
- Larger drag-safe rearrangement boundary: the icon layer now reserves enough
  invisible vertical headroom for normal drag arcs and the reorder abandon test
  allows extra horizontal slack beyond the resting pill. Drag still expands input
  only once at start and restores it at commit/abandon; the visual row, plate,
  reorder grid, and target-index math stay fixed.
- Configurable app icon shadows: dock icons now use a CSS-variable drop-shadow
  filter with a runtime toggle and tunable key/ambient color, offset, and blur.
  The shadow is scoped to the icon image/fallback only, so it does not affect
  layout, plate sizing, badges, drag follower shadow, or reorder math.
- Drag rearrangement landing feedback: committed pinned-icon drops now play a
  compositor-driven follower spring from the release position into the final
  slot, then hand off to the real icon at rest. Moved-slot drops get a stronger
  direction-aware squash/skew; same-slot drops get a smaller settle. The motion
  is sampled from the same damped response style as drag-abandon springback and
  avoids changing plate/input geometry or reorder math.
- Drag abandon polish: the hidden source tile no longer hides its running dot by
  parent opacity. Only the icon face disappears during drag, letting the dot fade
  out/in via its existing transition when the springback hands off to the real
  icon.
- **Native right-click context menu** (Qt/Kvantum). Separate C++/Qt helper
  `surfboard-menu` (`menu/`, built by `build.rs` via CMake, spawned per
  right-click like the plate) renders a real QMenu → picks up the user's
  QStyle/Kvantum theme and extends past the plate. It's its own top-level
  LayerShellQt surface (a QMenu xdg-popup can't grab without a pointer serial,
  which lives in the dock process), anchored by margins above the icon,
  keyboard-exclusive so it self-dismisses on focus-out / Escape / item pick — no
  backdrop (a fullscreen one flashed on teardown). Translucent (Kvantum-frosted);
  the blur is kicked from the first `paintEvent` so KWin applies it on frame one,
  not first hover. Rust `Menu{spec}` forwards the frontend spec and returns the
  pick via `window.__dock.menuResult`; opening a new menu kills the previous
  helper (generation-guarded) so menus never stack. Magnification stays live
  while open.

- Drop-to-pin: drag a .desktop from the desktop / a file manager onto the dock
  to pin it. HTML5 drop in the webview (read items via async getAsString — WebKit
  returns '' from getData for external uri-list; parse file:// out of the payload),
  Rust validates each is a real installed app (gio::DesktopAppInfo) and inserts at
  the drop-x index. The row opens a make-way gap (window/plate/input sized off
  renderTiles so no overflow/snap), a redundant drop zoom-flashes the existing
  icon, orange native drop highlight suppressed via *:drop(active) GTK CSS.
- Drag to reorder pinned icons: pointer-drag (native DnD images don't composite
  over the transparent layer-shell surface) with a transform-driven follower,
  compositor-only neighbour shifts while dragging, rAF-coalesced moves +
  deadzone, and a one-frame release handoff that avoids a preview-to-layout snap.
  The real order is committed once on release via the `reorder` bridge command,
  which rewrites pins.json. Reconcile now follows canonical `tiles` order
  off-drag so running-pinned apps honor pins.json across restarts (was inheriting
  window creation order). Right-click context menu MVP (DOM overlay — clips at
  plate).
- Full-icon hit target, punchier launch/close anims, frosted native tooltip.
- Animation decoupling from the window-event stream (frontend + Rust coalescing);
  launch bounce finishes its cycle before stopping.
- Input region: transparent icon window no longer eats clicks in its empty areas.
- Scroll over a grouped icon to cycle its windows (delta-capped + cooldown for
  trackpads); click on a fully-minimized group restores all its windows.
- Launch bounce: kept A (double-hop, default), added C (squash & stretch) as a
  switchable variant for the future settings toggle. WebKit inspector enabled.

## Notes / decided

- **Context menu stays a layer-window helper, not an xdg-popup.** A true
  xdg-popup would need a pointer serial from the dock process and would lose the
  current menu-as-window blur behavior. The current helper keeps Kvantum styling,
  KWin blur, focus-out dismissal, and simple process isolation. Its open
  animation is therefore the compositor's window-open animation and can vary per
  machine (stock KWin Scale ~200ms, or instant if animations are off) — accepted.
  The dev machine locally special-cases `kinetic_scale` to 160ms for
  `surfboard-menu`; that's user config, not shipped. **Blur wiring:**
  `surfboard-menu` must be left OUT of the better-blur-dx exclude list (so it
  IS frosted) but IN Round-Corners Exclusions.
  **Re-assessed 2026-07-10, verdict unchanged (keep status quo):** submenus
  now being real xdg_popups killed the appearance objection, but (a) a root
  xdg_popup must share the dock's Wayland client — menu moves into the GTK
  process, losing Kvantum/QMenu/vibrancy and picking up the blur-excluded
  `surfboard` class; and (b) plasma-shell is no escape hatch — the protocol
  has no Menu role, no grab, no popup_done (verified against the installed
  v8 XML), so it buys positioning we already have and zero dismissal. Full
  reasoning in docs/context-menu.md skip list.
- **Click vs scroll for grouped windows — RESOLVED by the thumbnail popup
  (2026-07-11, user redesign #1):** bulk click actions are retired for
  multi-window groups. Left-click on a ≥2-window tile toggles the thumbnail
  popup (the precise per-window surface); single-window tiles keep click =
  minimize/restore. Scroll = step through windows one at a time (with the
  popup staying up and outlining the active window when it's open on that
  group); middle-click on an icon = new window (close-individual moved onto
  the popup tiles: ✕ or middle-click). The popup also opens on hover dwell.
  See [docs/thumbnail-popup.md](docs/thumbnail-popup.md) D1/D3.
- **Dev:** the icon webview's WebKit inspector + dev toggles are reached from the
  **dock menu** (right-click empty dock area -> Web Inspector / Reload / Hit-bounds
  overlay / Launch bounce) since ZPR-11; WebKit's own (clipped) context menu is
  suppressed. The same hooks still exist on the console: `__bounce('a'|'c')` and
  `__dockDebug(true|false)` (outlines the hit bounds: icon faces/slots, the row
  strip, the last input region, and the routable bottom-edge strip). Kept as
  runtime hooks, not a compile-time flag, so they work on release builds too.
