# Pin model — architecture & design

**Status:** implementation in progress. Typed identity/migration, separators, and
presentation overrides are implemented. Folder pins now persist `kind: "folder"`
and `source.path` with the same stable ids (2026-09-24). They open the bounded Fan,
never match running windows, and derive a folder icon/name. Optional per-pin
`stack: {"view":"fan"|"grid", "limit":null|1..50}` preferences now persist
through the folder menu. A null limit follows the view default (Fan 8, Grid 50);
an explicit count survives a view change. Other pin kinds and fields below remain design. The
[bounded stacks plan](stacks-plan.md) supersedes the provider sketch for folders.
This supersedes the old `app_id`-string pin model and is the foundation several
backlog items build on
(ZPR-15 pin anything, ZPR-16 custom icons/names, ZPR-26 separators, ZPR-12
process/window matching, ZPR-14 context-menu follow-ups, and the eventual live
icons / stacks / plugin framework). Read this before touching any of those.

## The problem: `app_id` is doing three jobs at once

The legacy model stored each pin as a bare `app_id` string. That one string was
simultaneously:

1. the **identity** of the pin (`keyOf(g) = g.app_id`, used for reorder, drag,
   launch-bounce keys, minimize-geometry),
2. the **launcher** (`launch_app(app_id)` → `{app_id}.desktop`), and
3. the **window matcher** (the merge in `App.svelte`: a running task binds to a
   pin iff `task.app_id === pin.app_id`).

Enrichment is likewise app_id-only: `apps.rs::Resolver` turns an `app_id` into a
`{name, icon}` by finding `{app_id}.desktop` and resolving its themed icon. There
is nowhere to put an override, a non-app entry, or an alternate match rule.

Every limitation traces back to that collapse:

| Want | Blocked because |
|---|---|
| Pin a file / URL / folder / Trash (ZPR-15) | identity *is* an app_id; no type, no non-app payload |
| Custom name / icon (ZPR-16) | name+icon are *derived* from the app_id; no override slot |
| Separators / spacers (ZPR-26) | no way to hold a slot that isn't an app |
| Vim launched in Ghostty (ZPR-12) | launcher (`vim.desktop`) and the window's identity (`ghostty`) are forced to be the same string → the pin never binds to a window → bounces forever, mis-groups |
| Live icons, stacks, badges, jump lists | no seam for a pin to pull dynamic data |

## Principles

1. **Identity, launch, and match are orthogonal.** The one change that unlocks
   most of the list. What a pin *is*, what a click *does*, and which windows
   *bind* to it are three independent concerns.
2. **Presentation is override-able and detached.** Name and icon are optional
   overrides layered over the derived defaults. Because the icon is now a stored
   property rather than a live lookup, it can be **reloaded** (auto / on-demand /
   on-trigger) — cheap once detached.
3. **Dynamic data comes through providers.** Badges, folder contents, live icons
   (clock/weather), jump lists — all fed by a uniform provider hook. This is the
   plugin seam; stubbed now, filled later.
4. **The context menu is a union of contributors,** not a fixed list. `.desktop`
   Actions are one contributor among several.
5. **Escape hatches for outliers.** Regex/heuristic match rules and a manual
   "link this window to this pin" action. There will always be apps that don't
   self-identify cleanly; the model's job is to give the user the tools to force
   the link, not to be perfect automatically.

## Data model

A pin is a typed entity. Sketch (JSON; fields marked _(later)_ are the plugin
seam — reserved in the schema, not built in phase 1):

```jsonc
{
  "id": "u-9f3a12",          // stable identity, generated on create. THE dock key
                             //   (replaces app_id as keyOf) — survives renames,
                             //   re-pins, and app_id changes.
  "kind": "app",             // app | file | url | folder | separator | widget

  "source": {                // what this pin fundamentally IS (kind-specific)
    "app_id": "org.vim.Vim"  //   app:    canonical .desktop id
    // file:    "path": "…"
    // url:     "url": "https://…"
    // folder:  "path": "…/Downloads"
    // widget:  "provider": "clock"          // (later) plugin id
  },

  "launch": {                // what a CLICK does — defaults derived from source,
                             //   but independent (this is half the ZPR-12 fix)
    "action": "desktop",     //   desktop | exec | open | url | none
    "target": "org.vim.Vim",
    "actions": [             // sub-actions surfaced in the menu (.desktop Actions
                             //   + user-defined). See "Context menu" below.
      { "id": "new-window", "label": "New Window",
        "action": "desktop-action", "target": "new-window" }
    ]
  },

  "match": {                 // how running windows bind to this pin (ZPR-12). The
                             //   other half of the fix: matching ≠ launching.
    "rules": [
      { "field": "app_id",  "op": "eq",    "value": "org.vim.Vim" },
      { "field": "wm_class","op": "regex", "value": "(?i)ghostty.*vim" }
    ],
    "mode": "any",           //   any | all
    "launch_timeout_ms": 15000  // stop the launch bounce if nothing matches by now
  },

  "name": "Vim",             // presentation override (else derived from source)

  "icon": {                  // presentation override (else derived from source)
    "src": "path",           //   path | theme | dataurl | provider(later)
    "value": "…/vim.svg",
    "reload": "auto"         //   auto | ondemand | never  (later policy field)
  },

  "style": {                 // draw / sizing / styling metadata (esp. separators &
                             //   widgets; a separator can be ours or a user SVG)
    "variant": "builtin",    //   builtin | svg
    "svg": "…/divider.svg",
    "size":    { "w": 8, "h": 40 },
    "spacing": { "left": 12, "right": 12 },
    "opacity": 0.5
  },

  "providers": [             // (later) dynamic-data hooks — the plugin seam
    { "type": "badge",   "source": "unity-launcher-entry" },
    { "type": "content", "source": "folder-stack" }
  ]
}
```

### Identity

A generated stable `id` becomes the dock's key everywhere `app_id` is used today
(`keyOf`, reorder order, drag keys, launch-bounce keys). This decouples pin
identity from any app_id/name/icon so renames and re-pins don't lose a slot.
Minimize-geometry still keys the *window* binding by app_id (that's a window
property), but the pin it belongs to is identified by `id`. **This key change is
the biggest ripple** — see Migration.

### Kinds

- **app** — the common case; `source.app_id`.
- **file** — opens a file with its default handler.
- **url** — opens a URL.
- **folder** — opens a directory; the seed of macOS-style *stacks* (a folder pin
  with a `content` provider renders its entries as list/grid/fan — later).
- **separator** — occupies a slot, no launch, no match. Drawn by us (`style.variant
  = builtin`) or from a user SVG. Fixes the between-icons dead-click too, since a
  separator carves real non-interactive spacing (its `spacing`).
- **widget** _(later)_ — a live tile driven entirely by a provider (clock, weather,
  scripted). The bridge to the plugin framework.

### Launch

`action` + `target`, defaulted from `source` but overridable, plus `actions[]`
sub-entries. Decoupling launch from source is what lets a pin *launch* `vim.desktop`
while *matching* a terminal window — and lets a "file" pin open in a chosen app.

### Match — the ZPR-12 core

The merge stops being `task.app_id === pin.app_id` and becomes: a running window
binds to the pin whose `match.rules` it satisfies (`mode` any/all). Rules mirror
KWin's *Configure Special Application/Window Settings*: a `field` (`app_id`,
`title`, `pid`, `resource_name`, `process_name`, `executable`, `command`, or
`cgroup`), an `op` (`eq`, `contains`, or `regex`), and a `value`. Default for an
`app` pin is a single `app_id eq` rule — identical to today's behaviour, so
nothing regresses.

Two things beyond rules:

- **`launch_timeout_ms`** — the launch bounce currently never resolves for a pin
  whose process shows up under a different window identity. A per-pin timeout ends
  the bounce even when no window ever binds (the app genuinely launched elsewhere).
- **Manual link (escape hatch)** — the full settings UI should let a user assign
  a stray/unmatched window to a pin, writing a `match` rule (typically an
  identity/title `eq` or a user-tuned regex). This is the "give the user tools to
  smash outliers" path. Keep that editor out of the dock surface; the dock window
  is too constrained for reliable scroll, focus, and rich matching controls.

The *heuristics* (which fields, what auto-derived defaults, StartupWMClass parsing,
pid→cgroup, GTK app-id) are a hard, iterative problem — but the **model** just
needs to carry the rules, so it's stable while the heuristics evolve.

Current runtime example (until the full settings UI lands):

```json
"match": {
  "rules": [
    { "field": "app_id", "op": "eq", "value": "com.mitchellh.ghostty" },
    { "field": "title", "op": "regex", "value": "\\bVim\\b" }
  ],
  "mode": "all",
  "priority": 10,
  "launch_timeout_ms": 15000
}
```

`surfboard --check-wm` prints the live `app_id`, `title`, `pid`,
`resource_name`, `process_name`, `executable`, `command`, and `cgroup` values
available to these rules. Higher `priority` wins an overlap; equal priorities use
stable pin identity, so visual rearrangement never changes window ownership.
String matching is case-sensitive; regex rules can opt into case-insensitive
matching with `(?i)`. PID and resource name come directly from Plasma. Process
name, executable, command line, and cgroup are snapshotted from `/proc` when the
PID arrives and remain empty if the process exits or access is denied. These
identify the window-owning client; a Vim process inside Ghostty still requires
title matching or future terminal/shell integration.

Until the full settings UI exists, test custom matching by editing
`~/.config/surfboard/pins.json` and restarting/reloading the dock. A pin stores
rules under the JSON key `"match"` because `match` is reserved in Rust:

```json
{
  "id": "u...",
  "kind": "app",
  "source": { "app_id": "org.vim.Vim" },
  "match": {
    "rules": [
      { "field": "app_id", "op": "eq", "value": "com.mitchellh.ghostty" },
      { "field": "title", "op": "regex", "value": "\\bVim\\b" }
    ],
    "mode": "all",
    "priority": 10,
    "launch_timeout_ms": 15000
  }
}
```

### Presentation overrides + live reload

`name` and `icon` are optional; absent → derived via the existing `Resolver`
path. Manual reload is implemented by invalidating the resolved override cache;
`reload: auto` (theme change / file mtime) and `never` (owned bytes) remain later
policy options. Presentation identity is already detached from the app source.

### Style metadata

Sizing/styling for kinds that draw something non-standard — primarily separators
(builtin vs user SVG, width/height, side spacing, opacity) and later widgets. Kept
as a sub-object so app pins simply omit it.

### Providers _(later — the plugin seam)_

A uniform hook for dynamic data, reserved in the schema now, implemented with the
plugin framework:

- **badge** — unread/count overlays. *Not a dead end:* the Unity LauncherEntry
  D-Bus API (`com.canonical.Unity.LauncherEntry`, `count`/`count-visible`) is what
  Telegram et al. emit and what KDE's taskmanager reads. So badges = a D-Bus-fed
  badge provider — works for apps that emit it, not universal. No generic "unread"
  protocol exists; this is the honest ceiling.
- **content** — folder stacks / recent items (Downloads as list/grid/fan).
- **live-icon** — clock, weather, scripted tiles.

## Context menu — a union of contributors

The menu for a pin is assembled from independent contributors, not a fixed list:

- **pin management** — Pin/Unpin, Remove, this-pin Options.
- **window actions** — from bound windows: activate / minimize / close, the
  window chooser.
- **launch actions** — `launch.actions[]`. `.desktop` Actions are exactly the
  subset contributed by a `desktop` source; user-defined actions sit alongside.
- **provider items** _(later)_ — jump lists, recent files, plugin actions.
- **kind-specific** — folder → open in file manager; separator → remove; etc.

So `.desktop` Actions (ZPR-14) are one slice of one exhaustive per-pin menu, and
new capabilities add contributors rather than special-casing the menu.

## Storage & migration

`pins.json` evolves from `Vec<String>` into a versioned array of typed pins:

```jsonc
{ "version": 2, "pins": [ { …pin… }, … ] }
```

- **Auto-upgrade:** on load, detect the old shape (top-level array of strings) and
  wrap each as `{ id: <generated>, kind: "app", source: { app_id: <s> } }`, then
  write back in the new shape. No user disruption; old configs just work.
- **Global settings** stay in `config.json` (`Config`, currently `dock_mode`); the
  pin *list* stays in `pins.json`. Clean split: settings vs content.
- **Ripple:** `keyOf` moves from `app_id` to `id` across `App.svelte` (merge,
  reorder, drag, bounce keys) and the reorder bridge command rewrites by `id`.
  Minimize-geometry keeps app_id per window. Budget for this — it's the load-bearing
  refactor, and worth a dedicated phase-1 slice with the old behaviour preserved.

## Vision → model mapping

| Vision item | Lands in | Phase |
|---|---|---|
| Pin anything (ZPR-15) | `kind` + `source` + `launch` | core |
| Custom name/icon (ZPR-16) | `name` / `icon` overrides | core |
| Live icon reload | `icon.reload` | core (falls out of the override) |
| Separators/spacers (ZPR-26) | `kind: separator` + `style` | core, cheap |
| Vim-in-Ghostty / matching (ZPR-12) | `match.rules` + `launch_timeout_ms` + manual link | core model; heuristics iterative |
| Regex / KWin-style rules | `match.rules[].op = regex` | core model |
| `.desktop` Actions / jump lists (ZPR-14) | `launch.actions` + menu contributors | core actions; jump-lists = provider |
| Style/SVG separators | `style` | core |
| Badges | `providers: badge` (Unity LauncherEntry) | later / plugin |
| Live icons, stacks, recents, scripts | `kind: widget` + `providers` | later / plugin |

## Phased rollout

1. **Schema + migration + identity refactor.** ✅ **Done.** Typed versioned
   `pins.json` (`{version, pins}`, model/storage/matching in `src/pins.rs`),
   auto-upgrade from the legacy `Vec<String>` (order preserved, rewritten
   once), stable generated `id`, reorder keyed by `id`. `keyOf` keeps `app_id` for
   app tiles (pin/unpin continuity) and uses `id` for non-app pins. Behaviour-
   preserving — the foundation for the rest.
2. **Separators (ZPR-26).** **Done.** A built-in non-app kind with stable identity,
   variable-width row geometry, add/remove/reorder support, and no launch or match
   behavior. Custom separator styling remains part of the later style work.
3. **Presentation overrides (ZPR-16).** **Done.** Atomic name/icon overrides with
   validated path/theme/data-URL sources, independent reset, and on-demand reload.
   Automatic watching and owned-byte (`never`) policy remain deferred.
4. **Match spec (ZPR-12).** **Runtime foundation done.** Typed
   `app_id`/`title`/`pid`/`resource_name`/`process_name`/`executable`/`command`/
   `cgroup` rules support `eq`/`contains`/`regex`, `any`/`all` mode, explicit
   priority with stable-identity tie-breaking, behavior-preserving implicit
   app-ID matching, and bounded per-pin launch timeout. Full settings UI
   authoring remains later; direct `pins.json` edits are enough for runtime
   testing now.
5. **Launch actions + union menu (ZPR-14).** **Partly done.** `.desktop` Actions
   are surfaced and launched from app menus. The remaining work is the broader
   contributor-based menu shape: richer window actions, kind-specific
   contributors, and later provider/menu items.
6. **Provider seam → plugin framework.** Badges, stacks, live icons, jump lists.
   Its own epic.

## Open questions / known outliers

- **Auto-match heuristics** for terminal- and script-spawned apps are inherently
  imperfect (the window often only reports the host app's identity). The design
  accepts this and leans on regex rules + manual linking; getting the *defaults*
  good is ongoing tuning, not a one-shot.
- **Provider security/sandboxing** (scripted live icons, plugins) is deferred to
  the plugin-framework design — flagged here so the schema reserves space but the
  execution model is decided later.
- **Where widget rendering lives** (in the webview vs a native surface like the
  plate/menu) is a plugin-framework decision, out of scope here.
