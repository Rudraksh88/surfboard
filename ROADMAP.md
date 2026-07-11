# svelte-dock — Roadmap / Backlog

Ordered **cheapest effort → meatiest**. Tackle top-down. Keep this file updated
as items land or shift.

## Backlog

1. **Dock behaviour modes** _(meaty)_
   Dodge-windows, always-on-top, auto-hide, fixed (current). Plus edge-trigger
   to reveal the dock when auto-hidden (a thin always-present hot strip).

2. **Settings UI** _(meaty)_
   In-dock surface to configure the tunables/knobs (sizes, gaps, radius, blur,
   behaviour mode, etc.) and persist them.
   - Includes the **launch-bounce A/C toggle** (already wired as `bounceVariant`
     + `.dock.b-*`, just needs a control).
   - Persistence store already seeded: `~/.config/svelte-dock/config.json`
     (`Config` in main.rs, currently holds `dock_mode`); extend it here.
   - The dock menu (ZPR-11) already hosts quick toggles (dock style, launch bounce,
     hit-bounds); the full UI mirrors them and wires the disabled `Settings…` item.
   - **Top-clearance knob:** expose the reserved gap above the plate (how far
     windows stay off the dock — the layer-shell exclusive-zone strut). Today it's
     a fixed `WINDOW_MARGIN_BOTTOM` (8px) of slack folded into the exclusive zone
     in `svelte-dock-plate.rs`; make it a configurable tunable.
   - **Normalize `dock_mode` as an enum:** it's currently a `String` persisted
     verbatim (`main.rs` DockMode handler). Invalid input is benign today (plate +
     frontend both fall back to floating, so no visual desync) but `config.json`
     can end up holding a value that disagrees with the render. Deserialize/clamp
     to a known enum (unknown/missing → Floating) so the store is always valid —
     matters once the UI reads the mode back or a third mode is added.
   - **Window matching editor:** keep match-rule authoring out of the dock
     surface. The full UI should expose app/window identity samples, rule
     validation, priority, mode, and launch timeout with room for richer controls;
     the dock itself keeps only lightweight name/icon overrides.
   - **Recent Files controls:** the provider/config already support a global
     gate, a 1–10 hard-clamped limit, and sparse per-app overrides. Add the
     numeric slider and per-app inherit/show/hide controls here; the dock menu
     already exposes the quick global toggle.

3. **Task thumbnail hover popup** _(medium)_
   The window chooser, split out of the context-menu drop: hovering a grouped
   icon shows live per-window thumbnails (Windows 7/10/11 taskbar style) to pick
   / close individual windows. Replaces the old "window-chooser thumbnails in
   the menu" idea and resolves the click-vs-scroll ambiguity noted below.
   - **Design doc: [docs/thumbnail-popup.md](docs/thumbnail-popup.md)**
     (approved 2026-07-11; slices 1–2 of 4 done — helper + zkde v6 client +
     probe + grant; popup UI live-verified incl. current frames from
     minimized windows)
     — decisions D1–D6, 4 slices, skip list,
     plus a second probe round: minimized windows DO stream, N concurrent
     streams fine, `failed` immediate, node ids reused (use v6 serial), and
     the GStreamer fallback is dead (`object.register=false` → WirePlumber
     "target not found"; KPipeWire-only consumption).
   - **Feasibility probe (2026-07-11): live thumbnails are viable without the
     portal permission dialog.** KWin hides privileged globals from arbitrary
     clients but unhides those declared via `X-KDE-Wayland-Interfaces` in the
     client exe's desktop file — the mechanism the dock already uses for
     `org_kde_plasma_window_management` (`~/.local/share/applications/
     svelte-dock.desktop`). Adding `zkde_screencast_unstable_v1` there (or to
     a thumbnail helper's own desktop file) exposes direct KWin screencast:
     `stream_window(window_uuid)` — same uuids `wl.rs` already tracks — and
     the protocol surface is tiny (stream object → `created(node)` /
     `failed` / `closed`). Consumption: KPipeWire is installed and provides
     `PipeWireSourceStream`/`PipeWireSourceItem` (plasmoid-grade rendering
     from a PipeWire node id), but NOT the `Screencasting` client wrapper —
     the zkde protocol client is ours to generate (qtwayland
     protocol-client-sources, same pattern as LayerShellQt in the menu
     helper). GStreamer `pipewiresrc` exists as the GTK-side alternative.
     Natural shape: a Qt helper process like `svelte-dock-menu` (positioning,
     layer surface, kill-and-respawn, result protocol all transfer).

## Far Future / On Demand

- **Pin model phase 6 — provider seam → plugin framework**
  Badges, stacks, live icons, jump lists ([docs/pin-model.md](docs/pin-model.md)).
  Mostly a formality until the focus shifts fully to plugin/provider work; its
  own epic when it does.

- **Automatic presentation-icon reload**
  Name/icon overrides support explicit reload with a resolved-icon cache. Add
  file/theme monitors for `auto` and persisted owned bytes for `never` only when
  those policies have a settings surface and a demonstrated use case.

- **Native startup readiness handshake**
  The current startup sequence intentionally uses a frontend-controlled timing
  handoff: wait for row centering, then show the native plate shortly before the
  icon reveal. If real setups ever show plate/icon paint desync again, add an
  explicit `svelte-dock-plate` → Rust host → Svelte readiness signal so the icon
  reveal starts only after the native plate confirms its first painted frame.
  This adds IPC, lifecycle handling, and timeout fallback, so defer it unless the
  need is proven; it likely fits better once a plugin/extension framework or a
  broader native orchestration layer exists.

## Done (recent)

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
- Dock float modes — Floating / Docked (ZPR-9): a stylistic toggle (dock menu
  radio now; Settings UI later). Floating = current (8px gap above the screen
  edge). Docked = Catalina/flush: the whole dock drops to the edge (`bottomFill`
  0) and the plate is pushed off-screen at the bottom by its corner radius `r`
  (height `+r`, margin `-r`) so only its top corners show — flush bottom, rounded
  top. One reactive `bottomFill` drives all gap-keyed frontend geometry (icon
  float, input region, exclusive zone, tooltip/menu bottom, drag rest-Y, edge
  strip). The plate takes a `mode` command; the mode persists to
  `~/.config/svelte-dock/config.json` and is restored before the plate's first
  frame (no floating flash). Mode switch snaps (plate + icons move together;
  animating across the two-process split isn't worth it for a rare toggle). KWin's
  reserved strut / tooltip push is `exclusive_zone + margin`, so docked's negative
  margin is compensated back into the exclusive zone (floating unchanged) to keep
  windows off the plate and the tooltip tracking the icon.
  - _Deferred polish:_ the Floating↔Docked switch is an instant snap. A synced
    cross-process transition (ease the icon-row float + the plate margin/height +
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
  `svelte-dock-menu` (`menu/`, built by `build.rs` via CMake, spawned per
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
  `svelte-dock-menu`; that's user config, not shipped. **Blur wiring:**
  `svelte-dock-menu` must be left OUT of the better-blur-dx exclude list (so it
  IS frosted) but IN Round-Corners Exclusions.
  **Re-assessed 2026-07-10, verdict unchanged (keep status quo):** submenus
  now being real xdg_popups killed the appearance objection, but (a) a root
  xdg_popup must share the dock's Wayland client — menu moves into the GTK
  process, losing Kvantum/QMenu/vibrancy and picking up the blur-excluded
  `svelte-dock` class; and (b) plasma-shell is no escape hatch — the protocol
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
