# Unified rename / change-icon dialog — `surfboard-dialog`

Replaces the inline in-dock editor (ZPR-16 editing surfaces) with a native
Qt/Kvantum dialog following the `surfboard-menu` helper pattern. Also the
future prompt surface for preset import/export (roadmap item 1) — the spec is
field-driven, not hardcoded to pin editing.

**Why native:** the inline editor's "input randomly dies" bug family is
layer-surface keyboard interactivity on the GTK icon window. The dialog is its
own keyboard-exclusive layer surface (same proven mechanics as the menu), so
the whole `EditFocus` / `EditFocusSettled` three-stage handshake is deleted,
not fixed.

## Process model

Lazy-resident helper: spawned on first `EditPin`, then stays for the session
(menu helper pays Qt/Wayland/Kvantum init ~600ms at dock startup; the dialog
is rare, so first-open pays it instead). Same health-check / respawn / retry
shape as `ensure_menu_helper` (src/main.rs:3314). Stdin EOF ⇒ exit.

## Protocol (newline-delimited JSON, mirrors menu helper)

### Host → helper (stdin)

1. **Dialog spec** — opens the dialog, superseding any open one (the
   superseded dialog reports `cancel` with its own token first):

```json
{
  "token": "d-1699...",
  "offsetX": 123.4,
  "bottom": 140,
  "title": "Edit “Firefox”",
  "focus": "name",
  "okLabel": "Save",
  "cancelLabel": "Cancel",
  "fields": [
    { "type": "text", "id": "name", "label": "Name",
      "value": "Firefox", "placeholder": "Firefox" },
    { "type": "icon", "id": "icon", "label": "Icon",
      "preview": "data:image/png;base64,…",
      "defaultPreview": "data:image/png;base64,…",
      "override": { "src": "theme", "value": "firefox" } }
  ]
}
```

   - `offsetX` / `bottom`: identical semantics to the menu spec — px right of
     screen-centre (dialog centres on it, clamped to screen) / px above the
     screen bottom edge.
   - `focus`: field id to focus + select initially.
   - `override` is `null` when no icon override is set.
2. `{"op":"dismiss"}` — close the open dialog (reports `cancel`).
3. `{"op":"accept","token":"…"}` — the pending submit was validated and
   persisted; close silently (no further report).
4. `{"op":"reject","token":"…","message":"…"}` — validation failed; leave the
   dialog open, re-enable controls, show `message` as the inline error.

### Helper → host (stdout, one line per event, flushed)

- Submit (dialog **stays open, controls disabled/pending** until accept/reject):

```json
{"token":"d-…","action":"submit","values":{
  "name": "My Firefox",
  "icon": {"changed": true, "icon": {"src": "path", "value": "/home/u/x.png"}}
}}
```

  - text field value: the entry string, untrimmed (host trims).
  - icon field value: `{"changed":false}` (untouched) |
    `{"changed":true,"icon":null}` (reset to default) |
    `{"changed":true,"icon":{"src":"theme"|"path"|"dataurl","value":"…"}}`.
- Cancel: `{"token":"d-…","action":"cancel"}` — on Esc, Cancel button,
  focus-out, dismiss op, or superseded-by-new-spec.

## Presentation — full macdialog look (v2, replaces the v1 Kvantum widgets)

The card is a port of the user's `~/dev/macdialog` visual system into this
repo: **pure QtQuick/QML** (like `thumbnailer/`), no QtWidgets, no Kvantum.
Full rendering inventory with file:line refs:
`.frugal-fable/unified-dialog/macdialog-inventory.md`.

**Two resident processes, one protocol.** `dialog/` builds two binaries
(Better Blur DX keys blur rules on the resourceClass derived from the real
executable path, so blurred card + unblurred backdrop cannot share a binary):
- `surfboard-dialog` — the card. Speaks the exact stdin/stdout JSON protocol
  above (host side unchanged). Centered presentation: `offsetX`/`bottom` in
  the spec are accepted but ignored (kept for a future anchored variant).
- `surfboard-dialog-dim` — fullscreen backdrop (macdialog `Dim.qml`: black
  ~60%, fade 220ms in / 180ms out OutCubic, `KeyboardInteractivityNone`).
  Spawned and owned by the card process on first dialog; resident thereafter
  so the dim always maps BEFORE the card with no cold-start lag. Card→dim
  stdin lines: `show` / `hide`; dim→card stdout line `tap` when the backdrop
  is clicked (card treats it as cancel). Dim exits on stdin EOF.

**Card composition** (macdialog `Plate.qml` language, adapted to a form):
- Squircle: one cubic Bézier per corner, `k = 0.757`, radius 32 — factor the
  geometry into ONE function reused for fill / stroke / inner highlight /
  blur polygon (macdialog hand-duplicates it three times; don't copy that).
- Shadow: `MultiEffect` on the filled silhouette rendering into a
  transparent `shadowMargin` (window oversized, pixel-grid snapped); shipped
  knobs `shadowBlurMax 84 / shadowOffsetY 16 / shadowSpread 1.1`. The 1px
  outer stroke is a separate un-layered `Shape` (never resampled by the
  shadow texture). Inner highlight rim through `additive.frag` (zero-alpha
  additive trick), `rimAdditive` default on.
- Blur: port `SurfaceEffects::setBlurPolygon` (macdialog
  `src/surface.cpp:87-139`) — `setMask` + `enableBlurBehind` +
  `enableBackgroundContrast` with **centroid-inward point rounding**, empty-
  region teardown, region re-derived on every width/height/scale change, and
  the `{0,32,120,350}`ms post-map retry ladder. Needs KF6 KWindowSystem.
- Pixel grid: snap card size, shadow margin, and placement margins to grid 4
  (`snapUp`/`snapNear`); anchor Top+Left with explicit margins, centre
  computed manually with the macdialog 16%-of-screen-height upward bias.
- Typography: `Inter Variable` (weight + `variableAxes` set redundantly),
  `MacWhiteLabel.qml` ported whole — root MUST stay `QtQuick.Text` (Plasma
  Label wrapper = soft glyphs; load-bearing, documented in macdialog), 2.2×
  flat `layer.textureSize`. Do NOT port `additive-text.frag` (orphaned;
  shipped text is MultiEffect brightness/contrast).
- Layout top-to-bottom: headline (MacWhiteLabel `main`, 15px, the spec
  `title`); name entry; icon row (48px preview — `Kirigami.Icon` for theme
  names, `Image` for data-URIs/paths — + entry + small secondary pills
  `Choose File…` / `Reset`); error line (macdialog `bodyOverride` pattern:
  REPLACES, never appends, so the card doesn't grow per failure); button row
  (pill buttons, radius 50, height 34, primary = accent Save on the right,
  row/stack fit test with hidden measure copies).
- Entry fields: macdialog `inputBox` adapted to text mode (no mask, no
  reveal eye): recessed `Qt.rgba(0,0,0,0.28)` radius-9 rectangle, 1px border
  swapped out for the FocusRing when focused (field ring shows on ANY focus,
  not just keyboard nav — "keystrokes land here" rationale), IBeam
  HoverHandler, placeholder with its own font spec, `selectAll()` on
  prefill.
- Focus: `FocusRing.qml` ported whole (free-running snap animation, 110ms
  fades); Tab/Backtab/arrows handled per-item (`activeFocusOnTab` consumes
  Tab before parents — macdialog commit `3a014d6`), Esc/Return on the card.
  `stepFocus` order: name → icon entry → icon pills → Cancel → Save, wrap.
- Entrance/exit: settle-timer (32ms) gates `shown`; scale 0.90→1 300ms
  OutBack overshoot 2.2 + opacity 180ms OutCubic in; scale→0.94 150ms
  InCubic out, opacity held longer than scale so the 1-bit blur region never
  outlives the card. Blur polygon re-derived per animation frame.
- QtQuick FileDialog (portal) for Choose File…, image name filters.

**State mapping onto the protocol** (this is macdialog's retry mode, which
is convergently the same design):
- submit → `busy`: entries `readOnly` (not disabled — keeps focus/ring),
  dimmed 0.45 behind a 140ms delay timer, Save label swaps to `Spinner`,
  Cancel stays live ("a check that hangs must still be escapable").
- host `reject` → shake (Translate, decaying 9/-8/5/-3/0 ~260ms), ring goes
  `#ff453a` at 0.8 alpha, error line set, refocus offending field (icon
  errors → icon entry, else name), clear busy.
- host `accept` → exit animation, then report nothing further.
- cancel paths: Esc, Cancel pill, dim `tap`, `{"op":"dismiss"}`, superseded
  spec → emit `action:"cancel"`, exit animation, dim `hide`.
- Icon `changed` flag semantics unchanged from v1 (untouched ⇒ false;
  prefill-equal text counts as untouched).
- `SURFBOARD_DIALOG_NO_FOCUS_DISMISS=1` test hook retained where relevant.

**KWin effect rules** (layer-shell surfaces report as `managed +
normalWindow`; same traps macdialog documents): new
`scripts/install-dialog-kwin-rules.sh`, adapted from macdialog's
`install-kwin-rules.sh` — (1) `[Effect-better-blur-dx] WindowClasses` +=
`surfboard-dialog`, `surfboard-dialog-dim` (exclusion list; the card
supplies its OWN region — force-blur would frost the shadow margin; note
this INVERTS the v1 wiring where the card relied on force-blur), (2)
kinetic_scale blacklist entries for both classes, (3) `[Round-Corners]
Exclusions` += `surfboard-dialog` (substring covers both). Unload/load the
effects via qdbus — plain `reconfigure` doesn't re-read these.

## Rust host wiring (src/)

- `build.rs`: `build_helper("dialog", "surfboard-dialog")`.
- `src/wl.rs:72` blur class list: add `"surfboard-dialog"` beside
  `"surfboard-menu"`.
- New bridge command (lowercase tag, snake_case fields):

```rust
/// Open the native edit dialog for a pinned tile. Host composes the dialog
/// spec from authoritative pin state and owns the validate→persist loop.
EditPin { id: String, offset_x: f64, bottom: f64, focus: String },
```

- `ensure_dialog_helper` mirrors `ensure_menu_helper` (lazy, health-check,
  reader thread → glib future, retry-once on write failure). Helper results
  route to a host-side flow, NOT to the frontend.
- Flow state: `dialog_open: Rc<RefCell<Option<DialogFlow>>>` with
  `DialogFlow { token, pin_id }`; token-guard stale reports exactly like
  `menu_open`.
- `EditPin` handler: look up pin + app meta → derive title
  (`Edit “<effective name>”`), name value (override or derived), placeholder
  (derived name), current-icon preview (resolved effective icon data-URI, as
  menu header icons already are), `defaultPreview` (derived app icon
  data-URI), `override` (the raw `IconOverride`, if any) → write spec line.
- On `action:"submit"`: map values onto the existing SetPresentation
  internals — `pins::normalize_presentation`, `canonicalize_name_override`,
  `resolve_icon_override` (resolve only when `icon.changed`; otherwise pass
  the current override through untouched, no `validate_icon` revalidation) —
  then persist `pins::save`, broadcast `send_pin_state`, and send
  `{"op":"accept"}`. On any validation error: send `{"op":"reject","message"}`
  and keep the flow open. On `action:"cancel"`: clear the flow.
- **Delete**: `EditFocus` / `EditFocusSettled` commands + handlers
  (main.rs:1332–1361), `editFocusReady` JS call. The `KeyboardMode` edit
  machinery goes with them.
- **Keep**: `SetPresentation` + `ReloadPresentationIcon` (menu reset/reload
  items still use them), `send_presentation_result`.

## Frontend changes (frontend/src/)

- Menu actions `pin:rename` / `pin:icon` (App.svelte ~2582): replace
  `startEdit(...)` with
  `toRust({ type: 'editpin', id, offset_x, bottom, focus: 'name'|'icon' })`
  using the SAME `offsetX`/`bottom` anchor values the icon context menu
  computes for its spec (App.svelte:2126 region — `restRow(displayTiles)
  .centers[idx]` and the menu's bottom). Extract/reuse, don't re-derive.
- **Delete** (full inventory in
  `.frugal-fable/unified-dialog/inline-editing-inventory.md` §9): `editing`,
  `editInput` state; `startEdit`, `focusPresentationEditor`, `commitEdit`,
  `closeEdit`, `cancelEdit`, `editBlur`, `editKeydown`; the
  `finishPresentationSave` editing branch (keep its notice fallback); the
  edit-overlay/edit-bar DOM + styles; `EDITOR_INPUT_W/H` + the edit input-
  region expansion; `editfocus`/`editfocussettled` sends; `editFocusReady`
  handler; every `editing` guard in magnify/hover/input paths (magnification
  stays live with the dialog open, like the menu).
- **Keep**: `presentationResult` handler + `presentationNotice` (reset/reload
  results still arrive), `savePresentation`, all five pin menu items with
  unchanged labels (`Rename…` / `Change Icon…` now open the dialog).

## Packaging

- `packaging/PKGBUILD` helper loop: `dialog` and `dialog-dim` entries (both
  binaries installed to libexec).
- `build.rs`: `build_helper("dialog", "surfboard-dialog")` +
  `build_helper("dialog", "surfboard-dialog-dim")` (second configure is a
  cmake cache hit).
- `src/wl.rs` `IGNORED_APP_IDS`: both `"surfboard-dialog"` and
  `"surfboard-dialog-dim"` (this list keeps helper surfaces from appearing
  as dock task tiles — it is NOT blur wiring).
- No .desktop entry / Wayland grant needed (no restricted protocols).
- KWin effect rules: run `scripts/install-dialog-kwin-rules.sh` once per
  machine (see Presentation section). Runtime deps grow by Qt6 Quick/Qml,
  KF6 KWindowSystem, Kirigami QML plugin — all already present on a Plasma 6
  system.

## Preset-import reuse (roadmap item 1, later)

The name-collision prompt is a spec with `title`, one text field (prefilled
auto-resolved "Name (2)"), no icon field, `okLabel: "Import"`. Host-side flow
enum gains a variant; helper unchanged.
