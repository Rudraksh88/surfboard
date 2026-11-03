# Settings UI redesign plan

> History: this is the Svelte/WebKit Settings. The QML Settings
> (`stacks/ui/settings/`, [qml-dock-port.md](qml-dock-port.md), slice 7)
> replaced it, and package release 101 deleted it; read file references
> here at commit `8b994a4`.

Status: accepted 2026-07-14. Supplements docs/settings-ui.md (architecture doc,
still authoritative for host/protocol design). This doc owns the frontend
refactor + visual redesign of the shipped Settings UI.

## Verdict (analysis 2026-07-14)

Host side is solid and stays untouched: typed serde `SettingsCommand` protocol
with unknown-field rejection, revisioned canonical snapshots + echo,
rAF-coalesced previews, atomic saves, close-time flush, D-Bus preview vs
durable KConfig split. The problem is the frontend UI layer only:
`SettingsApp.svelte` (960-line monolith), `settings.css` (612 lines), and
`SurfaceControl.svelte`.

## Confirmed bugs (verified headless with captured host messages)

1. **Escape in a number input closes the whole Settings window.**
   `SurfaceControl.numberKeydown` handles Escape (cancel edit) but does not
   `stopPropagation()`; the event bubbles to the `svelte:window` handler which
   sends `{type:"close"}`. Captured live.
2. **Number field fights typing.** Typing `2` (starting "250") into Thumbnail
   width (min 180): `oninput` clamps to 180, previews 180, then the 220 ms idle
   timer **commits 180 to the host mid-typing**; the snapshot echo snaps the
   field back to the canonical value. Fix: keyboard path keeps local text while
   focused, clamps + previews + commits on blur/Enter only. Slider path keeps
   live preview + idle commit.
3. **Value clipping.** `.number-input` is 48 px wide; with the spin button,
   "28.0" renders as "28.(". Widen / restyle the value field.
4. **Defaults duplicated ~40x** in markup (`?? 28`, `?? 50`, ...) — drift risk
   vs Rust normalization; pre-snapshot UI renders fake values. Fix: gate the
   whole section render on `snapshot !== null` (show the existing "Connecting"
   state), then drop per-field fallbacks.
5. **Five copy-pasted preview/commit/reset families**
   (surface/layout/behavior/window/filesMenu, ~140 lines) — replace with one
   patch-channel factory.
6. Layout preview math hand-rolls geometry instead of reusing
   `lib/dock-geometry.js`.
7. Minor: `copyState` timeout never cleared; `window.__settings` closure goes
   stale on HMR remount.

## Why it reads AI-generated (delete list)

- Slogan headlines per section ("Glass, shaped precisely." / "Motion with
  intent." / "Useful, never crowded." ...).
- ALLCAPS kickers x6 ("LIVE COMPOSITOR PREVIEW", ...).
- Rainbow per-section accents (blue → teal → purple → teal → orange → cyan).
- Six simultaneous trust badges: "Live preview" chip + "LIVE" tags + "Synced"
  banners + renderer pills (SDF/CONTRACT/REALTIME/PIPEWIRE/NATIVE) + sync
  beacon + "Verified".
- Fake preview stage eats ~60% of the window (empty dark space, fake dock,
  auras, Advanced's pipeline diorama). The real dock stays visible below
  Settings *as* the live preview by design — the stage duplicates it, worse.
- Architecture lectures at users ("One canonical surface contract", "Lazy
  provider composition").
- "Studio" naming; 6.3–10 px fonts throughout.

## Redesign direction

Inspirations: Around app (structure) + KORG nanoPAD2 (control language).
References: ~/Documents/inspiration.webp, ~/Documents/around-app-ui.jpeg.

1. Kill the stage/inspector split. One scrollable content column of flat cards
   (Around's grid). The real dock is the preview; keep a tiny inline shape
   demo only where geometry needs visual reference (tooltip shape).
2. One accent color (warm coral from the brand glyph ≈ Around's gradient ≈
   KORG's red LED). Everything else neutral graphite. Accent = active state +
   one live-dot only.
3. Readable type scale: 13 px controls, 11 px hints, 15 px section title.
   Section title = plain name ("Appearance"); no slogan, no kicker.
4. Choice groups as KORG pads: dock style / launch animation → row of
   identical rounded pads, active pad = lit LED dot.
5. Status chrome → sidebar beacon only (already exists). Advanced keeps real
   diagnostics as a plain list + value table, drops the diorama.
6. Sidebar keeps its warm tint (already matches Around).

## Refactor order

**Pass 1 — plumbing, zero visual change** (do first, no approval needed):
- `patchChannel` factory replacing the 5 preview/commit/reset families;
- split the 6 sections out of `SettingsApp.svelte` into components;
- gate render on snapshot, drop scattered defaults;
- fix bugs 1–3 (Escape propagation, typing commit, value clipping);
- verify: build + headless screenshots of all 6 sections ≈ pixel parity.

**Pass 2 — re-skin**:
- new tokens (one accent, type scale), card layout, pad controls;
- pilot on Appearance only → screenshot → user approves → roll to the other
  five sections;
- delete stage markup + ~300 lines of stage CSS.

Decision (2026-07-14): no throwaway HTML mockup. Iterate on the live UI via
the headless loop; Appearance is the pilot for look approval.

## Headless iteration harness

vite dev server (`pnpm dev` in `frontend/`, strictPort 5173) + global
puppeteer (`ln -sfn /usr/lib/node_modules node_modules` in the script dir —
ESM ignores NODE_PATH) + `/usr/bin/google-chrome-stable`.

Stub before load:
```js
window.webkit = { messageHandlers: { settings: { postMessage: (m) => record(m) } } };
```
After load: `window.__settings.applySnapshot({revision, config, runtime,
settings_surface, surface_contract})` (shape per `push_settings_snapshot` in
src/main.rs; realistic `config` comes straight from
`~/.config/surfboard/config.json`) and `window.__settings.applyCatalog([...])`.
Screenshot each section by clicking its `nav button`. Captured `postMessage`
JSON verifies the outbound protocol (this is how bugs 1–2 were proven).

## Liquid Glass feasibility (verified in WebKitGTK 6.0, 2026-07-14)

Reference: https://aave.com/design/building-glass-for-the-web (Apple Liquid
Glass on the web). Their technique: `feDisplacementMap` driven by an
on-the-fly PNG map (red/green channels = x/y displacement, neutral gray
outside the lens), applied with `filter: url()` **to the content itself** —
not `backdrop-filter: url()`. Safari quirks they handle: fresh filter ID per
map update (cache bug), undocumented source-graphic size ceilings, lens-sized
specular regions.

Tested locally against the dock's real engine
(`/usr/lib/webkitgtk-6.0/MiniBrowser` under Xvfb, `GDK_BACKEND=x11`):

- `feDisplacementMap` via `filter: url()` on DOM content: **renders**.
- `backdrop-filter: blur() saturate()`: **works** — cheap component glass.
- `backdrop-filter: url(#filter)`: **silently ignored** — the Chromium-only
  path; never rely on it.

Strategy adopted: layered CSS + backdrop blur for component glass now; real
displacement refraction as a later scoped enhancement (e.g. slider-thumb lens
over its own small track — safe under WebKit size ceilings, needs canvas-
generated maps + fresh-ID churn). Test page:
`glass-feasibility.html` pattern is described here so it can be recreated.

## v2 design system (pass 2) — macOS System Settings language

User direction after the first "instrument" pilot: components must be
**familiar macOS controls**, not invented ones (KORG Player and Around are
macOS apps; the whole reference set is macOS design language). Reference
kit: Apple's macOS 27 Figma UI kit
(https://www.figma.com/community/file/1651309434229735362) — figma MCP
plugin is installed for exact-metric calibration once authenticated and the
kit is duplicated into the user's account.

- Fonts (all installed locally): **SF Pro Text** (UI, 13px), **SF Pro
  Display** (window/section titles), **SF Mono** (mono readouts where
  needed). Inter/Helvetica-Now demoted to fallbacks.
- One accent: `--accent: #ff7a59` signal coral used the way macOS uses its
  accent color: sidebar selection pill (white label on coral), slider fill,
  switch-on fill, focus rings. Everything else neutral.
- Tokens on `.settings-shell` (`--ink-*`, `--accent-*`, `--font-*`).
- Section layout: centered scroll column (`.section-column`, max 580px) of
  **grouped inset lists** exactly like System Settings: `.group-block` =
  small semibold header above (`.group-head`, holds the live shape-window
  readout + ghost reset) + `.group` rounded list card (12px radius,
  white/4.5% fill, hairline border, rows separated by inset hairlines) +
  `.group-footnote` caption below.
- `SliderRow.svelte` = macOS settings row: label + secondary text left,
  168px slider + value text field right; 4px track with accent fill,
  19px plain white knob (0.5px border + drop shadow), macOS inset text
  field with accent focus ring. Same verified settle/preview logic.
- Sidebar nav = macOS list rows: 32px, radius 7, active = accent fill +
  white text. No LED dots, no gradients.
- Still to build during rollout: `ToggleRow` (NSSwitch-style), segmented /
  radio choice rows for Behavior's dock-style + launch-animation groups,
  macOS-styled search field and per-app override rows for Files, plain
  diagnostics list for Advanced.

## Progress log

- 2026-07-14: analysis complete, plan accepted, this doc created.
- 2026-07-14: **pass 1 (plumbing) complete, headless-verified.**
  `lib/settings-channel.js` (+ node:test suite) replaces the five duplicated
  preview/commit/reset families; the six sections moved out of
  `SettingsApp.svelte` (960 → ~230 lines) into `lib/settings/*Section.svelte`
  using the same global classes (pixel parity confirmed by screenshot diff:
  0–0.4%, all from the two intended fixes below); render gated on the
  snapshot ("Waiting for the dock host…"), scattered `?? default` fallbacks
  dropped; Layout demo derives from `dock-geometry.js`. SurfaceControl:
  Escape/Enter stop propagation (Escape no longer closes the window,
  verified), keyboard edits keep raw text and only clamp+commit on
  blur/Enter while in-range typing still previews live (verified:
  typing "2" of "250" sends nothing; "250"+blur sends one preview + one
  commit; "50"+Enter commits the 180 clamp once), number field widened
  48→62px to stop value clipping.
- 2026-07-14: **pass 2 pilot (shell + Appearance) implemented,
  headless-verified** — v2 tokens/system above; shell re-skinned (plain
  section titles, breadcrumb/status-chip/studio names deleted, LED nav);
  Appearance = two cards (Dock plate / Tooltip, tabs eliminated — both
  visible) with per-card reset targets; GlassSlider protocol verified
  (typed edit → one grouped commit; Escape cancels without closing; drag →
  rAF-coalesced previews + one commit; tooltip reset sends
  `{target:"tooltip"}`). Old sections still render inside the new shell
  untouched.
- 2026-07-15: user feedback on the instrument pilot: better, but custom
  components still read "AI"; switch to **familiar macOS controls**
  (System Settings patterns, macOS 27 Figma kit as reference). Pilot
  rebuilt: GlassSlider → `SliderRow` (macOS row: label left, slider +
  text field right, white knob, accent fill), cards → grouped inset
  lists with headers above and footnotes below, sidebar → accent-pill
  selection, SF Pro/SF Mono type. Protocol re-verified (same four
  checks pass).
- 2026-07-15: pilot approved ("slider so on point"); nits fixed (wider
  aligned value fields, shape readouts removed).
- 2026-07-15: **v2 rollout complete — all six sections on macOS
  System Settings language.** Kit-calibrated from the user's duplicate
  (file uWNQ6y0pBN9DIuXhdIGGdy): rows 42px/py2/gap16, SF Pro Medium 510
  13/16 + 11/14 secondary, hairline quinary separators, controls h24 r6,
  popup pl12 + stacked chevrons, "Stepper/Inside Field" with 20px chevron
  column, checkbox 16px r5.5 accent, traffic lights 14px gap9
  (#ff5c60/#fac800/#35c759, 0.5px dark border). Component set:
  `SliderRow` (slider + stepper field), `ToggleRow` (38x22 NSSwitch),
  `PopupButton`/`PopupRow` (invisible native select over macOS popup),
  `DetailRow` (status lights + mono details). Behavior choice groups are
  popups; Files per-app rules use compact popups (Automatic/Always
  on/Always off); Advanced is grouped diagnostics + push-button
  maintenance row. Old stage CSS (~450 lines) and `SurfaceControl.svelte`
  deleted. Protocol verified end-to-end on every control type: popup →
  commit/dockmode, stepper → preview+idle commit, toggles →
  setpreviewsingle/filesmenucommit, per-app popup → recentoverride,
  Escape-in-field sends no close.
- 2026-07-15: rollout approved; post-rollout nits fixed (3d5cfa8):
  Toggle calibrated to the kit's regular Toggle node 478:1096
  (54x24 pill, 32x20 capsule knob, 2px inset, off = primary at
  6-10%); pop-up buttons swapped from native `<select>` (which opened
  WebKitGTK's GTK menu) to an in-page macOS menu — fixed-position to
  escape the group's overflow clip, checkmark on current, accent
  hover, click-away/scroll/Escape dismissal (Escape stops propagation
  so the window stays open); WebKitGTK's default button focus ring
  suppressed globally with per-control :focus-visible replacements;
  Advanced maintenance actions fill the row as a 4-column grid.
  All controls protocol-verified again through the new menu path.
- 2026-07-15 (4f6746e): menu selection broke under REAL pointer input —
  the window-level click-away pointerdown unmounted the menu (a sibling
  of the button, missing from the composedPath check) before the item's
  click fired; synthetic `.click()` in the harness had masked it.
  Lesson recorded: verify menus/popups with `page.mouse.click`, never
  `element.click()`. Also: menus now anchor macOS-style (selected item
  over the button, viewport-clamped); toggle capsule transform-centered
  with press-stretch keeping 18px travel (origin right when on);
  uniform action-grid padding; custom `OverlayScrollbar.svelte` (fade,
  smooth hover expand, drag) replaces the native WebKitGTK overlay bar,
  which cannot be styled or animation-tuned from CSS.
- 2026-07-15 (eff2d9c) final polish round: menu highlight is
  state-driven from open (was :hover — faded in under the resting
  cursor); toggle "bottom drift" was the knob's downward shadow against
  the bright accent track — near-symmetric now, integer top + X-only
  transforms; `scroll-fx.js` adds progressive-blur edge strips
  (backdrop-blur + gradient-mask strips in `.content`, opacity vars fed
  continuously from scrollTop — no threshold pops) and lerped wheel
  scrolling (0.16 lerp, clamped target, reduced-motion opt-out);
  traffic lights show macOS glyphs on group hover; redundant top-right
  close removed; focused nav row gets z-index above the selection pill.
  When headless-testing against live config remember the dock is
  running: config.json reflects the user's latest real selections, so
  "select the current value" is a correct no-op, not a bug.
- 2026-07-15 nit round (scroll fades + toggle + accent):
  - **Progressive-blur edge strips scrapped — WebKitGTK dead end on a
    translucent surface.** The strips rendered as hard dark rectangles
    in the real dock host: wherever the page itself is translucent
    (`.content` is rgba ~0.3 over the compositor), WebKitGTK composites
    the backdrop-filter snapshot against black, so the "blur" is a
    darkened opaque rect. (Over an *opaque* page background the same
    strips render fine in MiniBrowser — which is why headless Chrome
    and the feasibility test never caught it.) Replaced with a gradient
    `mask-image` on `.section-column` itself: `--fade-top/bottom =
    calc(44px * var(--fade-*-o))` stops, still fed continuously by
    scroll-fx.js, content dissolves at the edges instead of blurring.
  - **A masked ancestor masks even fixed-position descendants** (mask
    forces a stacking context; overflow doesn't clip fixed children but
    mask does). The in-page popup menus therefore portal to
    `main.settings-shell` via a small `use:portal` action — shell, not
    body, so they keep inheriting the `--ink/--accent` tokens. Menu
    anchoring is viewport-based (getBoundingClientRect) so it is
    unaffected by the reparent.
  - **Toggle "drift" was optics, not geometry.** MiniBrowser pixel
    measurement showed knob/track gaps identical in ON/OFF even at
    half-pixel offsets; the asymmetric shadow darkened the coral track
    11% below the knob vs 4% above. User resolved it their way: new
    accent `#0088FF`, knob 30x18 at 3px inset (1px breathing room all
    round), soft halo shadow, inset ring on the off track;
    `--accent-soft`/`--accent-line`/beacon glow updated to the blue.
  - All controls re-verified headless through the portaled menu path
    with real `page.mouse.click` (21 checks: geometry, mask vars,
    portal parent + token inheritance, anchor, choose/click-away/
    Escape dismissal, protocol messages, no orphan nodes). Toggle
    "state didn't flip" in the stub is expected — checked derives from
    the snapshot and there is no host echo headless.
- 2026-07-15 nit round 2:
  - **Indicator offset slider froze/misbehaved** while Bottom padding
    changed. Two failure modes, reproduced with an echoing stub host
    (layout patches merged back into the snapshot like the real dock):
    (a) Bottom = 4 → Indicator offset max =
    `bottom_padding - indicator_size` = 0 → range
    span 0 → `--fill: NaN%` and an immovable thumb ("froze");
    (b) shrinking Bottom below the committed offset left the thumb
    browser-clamped but the text field stale (showed the out-of-range
    canonical). Fix in SliderRow, generic: zero-span ranges disable the
    slider/field/steppers (fill 0), and the canonical→draft effect
    clamps into the *current* min/max so display follows a moving
    range. The Bottom↔Indicator coupling and the isolated-top/bottom +
    unified-sides padding model are intentionally unchanged.
  - Section title now left-aligns with group headings: `.title-block`
    mirrors the column geometry (580px centered, 2px column + 3px
    group-head inset = 5px left pad).
  - "Popup timing" row corners could peek past the group's rounded
    clip in WebKitGTK: `.group` gets `isolation: isolate` plus explicit
    11px corner radii on first/last rows.
  - Sidebar icons → Phosphor (`phosphor-svelte`, fill weight, 16px):
    PaintBrush / Layout / Sliders / AppWindow / FolderOpen / Wrench.
  - Sidebar footer de-slopped: beacon box + "Live revision n" mono
    line replaced by a quiet macOS status line (7px dot, green
    #35c759 when connected, 11px caption; dot-only in the narrow
    breakpoint). Revision still visible in Advanced diagnostics.
- 2026-07-15 nit round 4:
  - **Protocol extended (first host change since rollout):**
    `SettingsCommand::Zoom` (`{"type":"zoom"}`) — the green traffic
    light is now a real macOS-style zoom button. First cut used
    `set_default_size(monitor height - 80)`; live testing showed two
    holes: (a) the window only grows downward — Wayland clients cannot
    move themselves, so a centered window extended past the dock and
    off-screen, and the "KWin applies the final constraint" assumption
    was wrong (KWin honored the oversized request); (b) the blur/input
    mask stayed at the previous geometry — the region applied from the
    size notification races the buffer commit on a non-interactive
    resize (interactive resizes self-heal via continuous updates).
    Fix: zoom runs as a **one-shot KWin script over D-Bus**
    (`loadScript`/`Script{id}.run`/`stop`, same session-bus stack as
    the Better Blur worker): `workspace.clientArea(KWin.MaximizeArea,
    w)` knows the real work area (dock strut included, invisible to
    GDK) and `frameGeometry` assignment can move+resize → fills the
    height around the current x/width with a 16px margin. Window
    matched by resourceClass `surfboard-settings-surface` (caption
    fallback). Host then schedules `SettingsSurfaceMask::refresh()` at
    +300ms — resets the last-size guard and re-applies the region +
    queue_render. Scripting mechanics verified against live KWin with
    a probe script (journal print). Parse test added beside minimize.
  - **Second pass after live testing — the script variant above never
    actually moved the window.** KWin JS-scripting gotchas, all verified
    against the live compositor:
    - Mutating a `frameGeometry` copy (`const g = w.frameGeometry;
      g.y = …; w.frameGeometry = g;`) is a **silent no-op** — the QRectF
      gadget copy is immutable in KWin's QJSEngine, so the original rect
      gets reassigned. `Qt.rect()` does not exist in JS scripts (only in
      declarative ones, and `loadDeclarativeScript` fought back with a
      component cache keyed by path plus a "File name case mismatch"
      loader error — abandoned).
    - Object-literal assignment (`w.frameGeometry = {x,y,width,height}`)
      does reach KWin, but applies **lazily** — the configure only takes
      effect whenever the client next commits a buffer, which for an
      idle GTK/WebKit window can be much later or never.
    - `Window.setMaximize(vertical, horizontal)` is the right vehicle:
      KWin-managed like a user-initiated maximize, applies immediately,
      fills exactly `clientArea` height keeping x/width, and toggles back
      to KWin's restore geometry. The script matches the exact process and
      Settings app id without changing focus; host calls are serialized so
      rapid presses cannot race KWin's process-global script registry.
    - Restore geometry can be poisoned by raw script writes/fullscreen
      experiments; interactive move/resize resets it.
  - **Stale blur root-caused and reproduced on screenshots**: the Settings
    client was sending a new pixel-sized blur region for every allocation.
    That size-specific Wayland state could land one surface commit behind a
    discrete geometry jump, leaving better-blur-dx clipped to the previous
    size. The first repair (a 220ms settle refresh plus global effect
    reconfigure) hid the race but visibly lagged and could disrupt every
    blurred window. Final fix: the dedicated Settings app id now takes Better
    Blur's compositor-owned force-blur geometry path, despite the shared
    `surfboard` process name remaining blacklisted for the dock's giant input
    surface. KWin resizes the blur atomically with the toplevel, as it does for
    regular translucent applications. The Better Blur geometry hook also
    refreshes SDF effect bounds on `windowFrameGeometryChanged`. Only the
    rounded input region remains allocation-specific in the client; there is
    no client blur region, blur debounce, or effect-wide reconfigure.
  - Settings-window persistence now records geometry only during a resize
    explicitly begun from the custom window frame. Maximize, quick-tile and
    zoom configure events cannot overwrite the last normal restore size.
  - Hover fades unified on the pop-up button's timing (tailwind
    duration-200 ease-out = `all 200ms cubic-bezier(0,0,.2,1)`):
    push-buttons (maintenance), ghost reset, stepper chevrons,
    link-row. Menu items stay instant on purpose (macOS menus snap;
    the state-driven highlight round established that).
  - Maintenance group moved to the top of Advanced.
  - Collapsible sidebar (max-width 740px icon-only mode) removed —
    the host enforces MIN_WIDTH anyway, the collapse never triggered.
  - **Package manager: pnpm → bun** (`bun install` / `bun run dev`;
    pnpm-lock.yaml deleted, bun.lock committed).
- 2026-07-15 nit round 3: sidebar icons re-swapped Phosphor → Lucide
  (`@lucide/svelte`, stroke style, 16px/2px): palette,
  panels-top-left, sparkles, gallery-vertical-end, folder-open,
  wrench; phosphor-svelte removed. Lucide is stroke-based — the nav
  `fill: currentColor` rule had to go or the glyphs render as filled
  blobs. User polished window chrome (15px lights, hover glyphs incl.
  green fullscreen-style dot, tailwind utilities in markup) and
  flattened sidebar/content backgrounds (tint gradients commented
  out, `bg-black/20`).
