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

Lazy helper with an idle exit: spawned on the first dialog (the menu helper
pays Qt/Wayland/Kvantum init ~600ms at dock startup; the dialog is rare, so
an open pays it instead), and gone 20 s after its last dialog closes
(`SURFBOARD_DIALOG_IDLE_MS`). Resident, the card and its full-screen dim held
about 440 MiB, most of it GPU memory, for the rest of the session after one
rename (measured 2026-11-30). Before leaving it closes its stdin, unless a
request is already in it: a request written after that fails at the host,
whose one retry starts a fresh helper (`DialogHost::present`). The host takes
an EOF only from the current helper (spawns are numbered): it clears that
helper's open flow and reaps it, so a replaced helper's late EOF never drops
its successor's dialog. Same health-check / respawn / retry shape as
`ensure_menu_helper` otherwise. Stdin EOF ⇒ exit.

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
      "override": { "src": "theme", "value": "firefox" } },
    { "type": "choice", "id": "pins", "label": "Pins — 12 included",
      "value": "merge", "options": [
        { "value": "merge", "label": "Merge with current pins",
          "detail": "Keep current pins and append new ones" },
        { "value": "replace", "label": "Replace current pins",
          "detail": "Make these pins the complete dock" }
      ] }
  ]
}
```

   - `offsetX` / `bottom`: identical semantics to the menu spec — px right of
     screen-centre (dialog centres on it, clamped to screen) / px above the
     screen bottom edge.
   - `focus`: field id to focus + select initially.
   - `override` is `null` when no icon override is set.
   - `body` (optional): an alert's informative text, under the headline. See
     the body/error rule below.
   - `destructive` (optional): the primary pill — and the rings that follow the
     accent — go system red (`#ff453a`), the way an AppKit alert marks the
     action it cannot take back.
   - `fields` may be empty: a spec with `title`, `body` and buttons is a
     confirmation. `hasText`/`hasIcon` already gate every field-bound part of
     the card, so nothing else has to know.
   - A `choice` field is one radio-card group. `value` selects its safe default;
     each option may carry secondary `detail` text and `disabled: true`.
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
  - choice field value: the selected option's string value.
  - icon field value: `{"changed":false}` (untouched) |
    `{"changed":true,"icon":null}` (reset to default) |
    `{"changed":true,"icon":{"src":"theme"|"path"|"dataurl","value":"…"}}`.
- Cancel: `{"token":"d-…","action":"cancel"}` — on Esc, Cancel button,
  focus-out, dismiss op, or superseded-by-new-spec.

## Presentation — full macdialog look (v3; v2 replaced the v1 Kvantum widgets)

The card is a port of the user's `~/dev/macdialog` visual system into this
repo: **pure QtQuick/QML** (like `thumbnailer/`), no QtWidgets, no Kvantum.
Full rendering inventory with file:line refs:
`.frugal-fable/unified-dialog/macdialog-inventory.md`.

**Two processes, one protocol.** `dialog/` builds two binaries
(Better Blur DX keys blur rules on the resourceClass derived from the real
executable path, so blurred card + unblurred backdrop cannot share a binary):
- `surfboard-dialog` — the card. Speaks the exact stdin/stdout JSON protocol
  above (host side unchanged). Centered presentation: `offsetX`/`bottom` in
  the spec are accepted but ignored (kept for a future anchored variant).
- `surfboard-dialog-dim` — fullscreen backdrop (macdialog `Dim.qml`: black
  ~60%, fade 220ms in / 180ms out OutCubic, `KeyboardInteractivityNone`).
  Spawned and owned by the card process on its first dialog, and kept while
  the card runs, so the dim maps BEFORE the card with no cold-start lag
  (`build.rs` copies it beside the card; the package installs both). Card→dim
  stdin lines: `show` / `hide`; dim→card stdout line `tap` when the backdrop
  is clicked (card treats it as cancel). Dim exits on stdin EOF.

**Placement is draggable, and the surface does not move.** The card's layer
surface covers the whole output; the card is an Item placed inside it, and
`QWindow::setMask` — the input region on Wayland, already computed for the blur
— confines input to the card's squircle so clicks outside still reach the
backdrop. Dragging is then plain arithmetic on `x`/`y`.

The first attempt moved the surface via layer-shell margins and was unusable:
pointer positions are surface-local, and motion events arrive faster than the
compositor applies a margin change, so each event re-applied a delta measured
against a stale position and the card bolted across the screen. No amount of
correction math fixes that from inside the surface — the fix is for the surface
to hold still. Drag positions use the smallest step that is a whole number of
both logical and physical pixels: 2 logical / 3 physical pixels at 150%, or
4 logical / 5 physical pixels at 125%. This keeps the painted outline and its
integer `QRegion` blur boundary moving together. Physical-only snapping leaves
fractional logical positions that the mask rounds separately. The bridge reads
`QQuickWindow::effectiveDevicePixelRatio()` and notifies QML when it changes;
`Screen.devicePixelRatio` can report 2 even when the Wayland surface uses 1.5.
The grid is derived from the protocol's scale in 120ths. Release returns to the
4px logical grid. Positions are clamped so the card itself stays on the output
(its shadow may run off), and each open starts centred again. The mask and blur
region track `card.x/y`, so they follow the drag.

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
- Glass edge (2026-11-09): with `bellRim` (default on) a `ShaderEffect`
  (`qml/shaders/bellrim.frag`) replaces that flat rim with the Grid panel's
  bell light (docs/stacks-grid-revamp.md "Bell rim"), evaluated per fragment
  as `paintBellLight` paints it: the top and bottom light swells to mid-edge
  in a cosine bell (0.70 at the ends), a rim runs down the sides fading out at
  mid-height, and a glow under it falls off exponentially, all dithered and
  added plus-lighter inside the outline's inner edge (0.5 px in). The
  painter's contours keep the corner radius and move the corner inwards, so
  the shader solves each point's depth on the card's own cubic (exact to
  1e-4 px against those contours) rather than using a distance function.
  Values are the user's Grid glass (`stacks.grid.glass`): rim 1.0 px at
  0.328, glow 30.7 px at 0.04, `rimIntensity` scaling both. That
  multiplier is the rim knob (`Dialog.qml`): 0.75, since the Grid's values
  were tuned on its lighter panel and read too bright on this dark fill.
  `~/dev/macdialog` carries the same shader; keep the two in step.
- Dark ring: the 1px outline (still centred on the edge, over the blur
  region's staircase) takes the Grid panel's ring gradient through
  `ShapePath.strokeGradient` (Qt 6.12): 50% black at the sides, easing to
  `outlineCenterStrength` 0.45 of that across the top and bottom, full within
  radius × `outlineCornerReach` 0.3 + 1 px of each side (plate rules' 0.005
  to 0.25 clamp). A centre strength of 1 is the flat outline.
- Blur: port `SurfaceEffects::setBlurPolygon` (macdialog
  `src/surface.cpp:87-139`) — `setMask` + `enableBlurBehind` +
  `enableBackgroundContrast` with **centroid-inward point rounding**, empty-
  region teardown, region re-derived on every width/height/scale change, and
  the `{0,32,120,350}`ms post-map retry ladder. Needs KF6 KWindowSystem.
  **Release 111:** since Better Blur DX's global alpha mask (2026-09-19), a
  window that asks for blur itself gets its region's bounding box carved by
  its own alpha. The card's soft shadow then filled the corners with frost
  (square blur corners). The host now publishes kind `region` for
  `surfboard-dialog` over D-Bus while that mask is on (`src/plate_blur.rs`),
  so the polygon is the blur shape again. Its 1 px steps fall under the
  card's dark outline (rig, `iconglass/session-dialog.sh`).
  **2026-12-05:** where the effect reads alpha shadow-keyed (capability
  `alpha-keyed`, fork commit 3bc69ca) the host publishes kind `alpha-keyed`
  instead: the card's pure black shadow keys to nothing and gets no blur,
  and the blur takes the card's antialiased corners in place of the
  polygon's steps, as macdialog's plate does. Older effects keep `region`.
- Pixel grid: snap card size, shadow margin, and placement margins to grid 4
  (`snapUp`/`snapNear`); anchor Top+Left with explicit margins, centre
  computed manually with the macdialog 16%-of-screen-height upward bias.
- Typography: `Inter Variable` (weight + `variableAxes` set redundantly),
  `MacWhiteLabel.qml` ported whole — root MUST stay `QtQuick.Text` (Plasma
  Label wrapper = soft glyphs; load-bearing, documented in macdialog).
  MultiEffect brightness/contrast stays enabled. Its source layer uses RGBA16F
  to preserve antialiased coverage in the 8/255-alpha secondary text before
  amplification. The texture is 2× the displayed physical size (explicit
  `layer.textureSize` bypasses Qt's automatic DPR scaling), with mipmaps for
  filtered reduction at rest and during the card animation. Do NOT port
  `additive-text.frag` (orphaned; shipped text is MultiEffect brightness/contrast).
- Layout top-to-bottom (v3, 2026-08-20 — the parked v2 card was reviewed and
  revised here): **64px icon slot** (macdialog `Plate.qml:886` position —
  `Kirigami.Icon` for theme names, `Image` for data-URIs/paths), which is the
  live preview of the pending icon AND the primary way to change it (click =
  picker, hover 1.05 / press 0.94); headline (MacWhiteLabel `main`, 15px, the
  spec `title`); name entry; icon entry; the `Choose File…` / `Reset` actions
  as **borderless text buttons** (`TextButton.qml`: label 85% → 100% on
  hover/focus, button-sized padding kept) so they read as secondary to
  Cancel/Save; the disclosed tips block; error line (macdialog `bodyOverride`
  pattern: REPLACES, never appends); button row (pill buttons, radius 50,
  height 34, primary = accent Save on the right, row/stack fit test with
  hidden measure copies).
  - **Never hand `Image.source` a bare path.** A `/home/…` string assigned to
    a `url` property is resolved against the QML component's base URL: from a
    directory (`SURFBOARD_DIALOG_QML_DIR`) it becomes `file:///home/…` and
    works, from the shipped resource it becomes `qrc:/home/…` and the preview
    goes silently blank. This is why the live icon only ever broke in packaged
    builds while the preview script looked fine. `DialogBridge::fileUrl()`
    (`QUrl::fromLocalFile`, which also percent-encodes spaces and `#`) is the
    single conversion point; data URIs are absolute and pass through untouched.
    Preview images decode at 2× their displayed physical size, including the
    output DPR, so small SVG intrinsic sizes do not limit sharpness. SVG file
    requests let Qt supply the DPR; data URIs and ordinary rasters supply it
    explicitly. Mipmap filtering keeps raster images smooth while reducing
    them into the icon slot and during hover/entrance scaling.
  - A value that resolves to nothing — bad theme name, missing file, malformed
    URI — renders the theme's **`unknown` icon**, never an empty hole, which
    reads as the dialog losing the icon rather than the value being wrong. The
    two loaders expose `applicable` independently of `status` so visibility
    never binds back into `source`, and `Kirigami.Icon.fallback` is cleared so
    the shared placeholder speaks for both.
  - There is exactly ONE icon preview, in the header slot. v2 also carried a
    48px tile beside the icon entry — the same picture twice, and the header
    slot macdialog reserves for it stood empty.
  - **One text column**: headline, both field labels, the tips, the error line
    and the text buttons' labels all sit on the entry's own text inset
    (content margin 20 + field inset 12 = 32 from the card edge). Field plates
    and Cancel/Save span the full content width, so the plates hang 12px wider
    on each side of that column.
  - **Error slot** reserves ONE line (17px), not two. A single-line rejection —
    which is all of them today — never moves the card; a two-line message grows
    it by exactly that line.
  - **Body vs error line.** A spec that sends `body` renders it as macdialog
    does (`Plate.qml:911`): directly under the headline, `variant: "sub"` at
    15px, with the headline's bottom margin closing from 18 to 5 — the body
    belongs to the headline, where a field would want its air back. Such a card
    takes its rejection *in the body*, replacing it, and the low error slot
    reserves nothing: a confirmation has no form to point an error at, so a
    reserved line there would just be a gap above the buttons. A card with
    fields is unchanged — body absent, error low, line reserved.
    Both labels are the same secondary label the reference uses; measured
    against a live macdialog card, glyph peaks land at 131 vs its 127 (the
    difference is the backdrop behind a translucent card, not the text).
- **Help disclosure**: 28px round affordance on the card's top-right (macdialog
  `Plate.qml:832` geometry), marked **"i"**, not "?" — it discloses input rules
  rather than opening help. Tapping expands a tips block under the icon field
  (170ms OutCubic, card height follows); it sits in the tab round after
  `Reset`, and starts collapsed on every open. The copy states what
  `resolve_icon_override` actually accepts: theme name, absolute path, or
  `data:image/…`; SVG/PNG/JPEG/WebP; 8 MiB; resolved icons cached until Reload
  Icon. The FileDialog name filters were narrowed to those four formats — v2
  offered `*.bmp *.gif *.ico`, which the host rejects on submit.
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
- Choose File… is the **desktop's own chooser, out of process**: the helper
  sets `QT_QPA_PLATFORMTHEME=xdgdesktopportal` (unless already set) before
  `QGuiApplication`, so QtQuick's FileDialog delegates to
  xdg-desktop-portal-kde. Without a platform theme Qt falls back to its own
  bundled QML dialog, which lands as a second window of THIS application —
  unstyled, and frosted by the card's blur rule because KWin keys blur on the
  resourceClass. That fallback was the "blurred file picker with wrong
  colours".
- The **backdrop comes down with the card** for the duration
  (`dialogBridge.setBackdrop(false)`): the dim is an Overlay layer surface and
  the chooser is an ordinary window, so it opens UNDERNEATH — dimmed, and
  blurred by the compositor's force-blur on the dim's class. That stacking, not
  the styling, is most of what made the picker look broken.
- While the chooser is up the card **unmaps** (`visible = false`, blur polygon
  cleared, `shown` left true so the return is instant and replays no entrance):
  an Overlay-layer surface floats above the portal window and would swallow
  every click inside its own bounds. `restoreAfterPicker()` re-maps, re-derives
  the region, and re-runs the post-map ladder via
  `dialogBridge.refreshBlurSoon()`. The dim stays up throughout.

## Previewing the card standalone

`scripts/dialog-preview.sh` runs the helper with no dock, no cargo and no
makepkg: it cmake-builds `dialog/` into `build/dialog` (~5s cold, ~1s warm),
sends a demo spec, and answers the protocol the way the host would — a submit
is accepted, or rejected with `--reject "message"` to exercise the error line
and the shake. Focus-out dismissal is off, so screenshotting or alt-tabbing
does not close the card.

```sh
scripts/dialog-preview.sh                    # build + show
scripts/dialog-preview.sh --no-build         # QML-only edit: just re-run
scripts/dialog-preview.sh --reject "Theme icon 'foo' was not found"
scripts/dialog-preview.sh --icon /path/to.png --name "My Firefox" --focus icon
scripts/dialog-preview.sh --spec my-spec.json   # exact host wire line
```

**QML loads from disk**, not from the resource: `SURFBOARD_DIALOG_QML_DIR`
(the script points it at `dialog/qml`) makes `main.cpp` load `Dialog.qml` /
`Dim.qml` as local files, so a cosmetic change is a re-run rather than a
rebuild. Only `main.cpp`, the shader, or adding a new `.qml` to CMakeLists
needs the build step. The shader is deliberately pinned to `qrc:` in
`SquircleSurface.qml` — the compiled `.qsb` only exists inside the binary —
and `--no-live` runs the shipped resource path when you want to check exactly
what ships. Unset, the env var changes nothing: packaged runs stay on `qrc:`.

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
- Icon `changed` flag: untouched ⇒ false, and prefill-equal text counts as
  untouched (`text !== initialIconText` — v2 declared this but did not
  implement it: any keystroke set the flag).
- An **emptied icon entry submits as a reset** (`icon: null`) and previews the
  default, instead of earning the "cannot be empty" rejection listed as known
  polish. Clearing the field is the same request Reset makes.
- **Nothing outside the card dismisses it.** Focus-out cancellation and the
  backdrop `tap` → cancel path are both gone (2026-08-20): losing keyboard
  focus — another surface taking it, a click on the dim, the portal chooser
  opening — is not an answer to the dialog. Save, Cancel, Esc and the host's
  `{"op":"dismiss"}` are the only ways out, so the
  `SURFBOARD_DIALOG_NO_FOCUS_DISMISS` hook and the `seenActive` bookkeeping it
  needed are deleted. The dim still reports `tap`; the card drains and ignores
  it.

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

## Preset-import reuse (roadmap item 1) — SHIPPED 2026-08-20

The helper is unchanged, as planned: the import prompt is just a spec with one
text field and no icon field, and `hasText`/`hasIcon` already gate the icon
slot, the icon entry, the secondary actions and the tab order. What it looks
like: `title` = `Import “<name from the file>”`, one field labelled **Save as**
prefilled with the auto-resolved free name (`Night (2)`) and placeholded with
the name the file asked for, `okLabel: "Import"`.

Host side:

- `DialogFlow` gained a `kind`: `DialogKind::EditPin { pin_id }` |
  `DialogKind::ImportPreset { settings }`. The decoded, already-normalized
  `DockSettings` rides in the flow — only the name is still in question.
- `ensure_dialog_helper` / `show_native_dialog` / `send_dialog_op` became
  `DialogHost` (`src/main.rs`), one `Rc` holding the child, the open-flow slot
  and everything the flows validate against. Both script-message closures (the
  dock page opens pin edits, the Settings page opens imports) clone that one
  handle, and the single reader dispatches submits per variant.
- Import submit → `presets::Store::add`, which is deliberately NOT `save`: it
  refuses a taken name instead of replacing that preset's file, and leaves
  `active_preset` and the live settings alone. A name that is taken comes back as a `reject`, so
  importing can never overwrite a preset silently (settings-baseline
  semantics).
- `offsetX`/`bottom` are sent as 0 and ignored, like every other spec — the
  card centres itself. The dim covers the output, so the prompt dims the
  Settings window it was launched from; that is the price of one dialog path.

Deleting a preset uses the same path with no fields at all:
`DialogKind::DeletePreset { name }`, a spec of `title` + `body` + `destructive`
and `okLabel: "Delete"`. The body states what the list cannot show, and differs
for the active preset (deleting that one also drops the baseline to factory
defaults). Nothing is removed until the card comes back accepted; the
`SettingsCommand::DeletePreset` handler now only opens the confirmation.

Failures *before* there is anything to name (unreadable file, foreign JSON, a
newer format version) never open the card. They go to the Presets section's own
result line via `window.__settings.applyPresetNotice`.

Preview it standalone with a hand-written spec:

```sh
scripts/dialog-preview.sh --spec /tmp/import-spec.json   # see docs/preset-files.md
```

**Screenshot trap:** grabbing a shot while this card is up can make it submit on
its own (an empty-name submit arrives with no user input). The card is a
keyboard-exclusive layer surface and the screenshot tool's focus grab/release
can hand it a stray Return. It is an artifact of screenshotting, not of the
spec — with no screenshot the card sits untouched indefinitely. Use `--keep` so
one stray submit does not end the preview session.
